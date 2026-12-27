//! MIDI parsing (midly) + playback through the Windows "Microsoft GS Wavetable Synth" (midir).
//! The parsed note list is what the piano roll draws.
use midly::{MetaMessage, MidiMessage, Smf, Timing, TrackEventKind};
use std::{
    collections::HashMap,
    path::Path,
    sync::{
        atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed},
        Arc, Mutex,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

pub struct Note {
    pub start: f64,
    pub end: f64,
    pub pitch: u8,
    pub ch: u8,
    pub vel: u8,
}

pub struct MidiScore {
    pub notes: Vec<Note>, // sorted by start
    pub events: Vec<(f64, Vec<u8>)>,
    pub length: f64,
    pub title: Option<String>,
    pub lo: u8, // keyboard range shown (starts on a C)
    pub hi: u8,
    pub has_drums: bool,
}

enum Item {
    Tempo(u32),
    Msg(Vec<u8>),
    On(u8, u8, u8),
    Off(u8, u8),
}

pub fn load(path: &Path) -> Result<MidiScore, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let smf = Smf::parse(&bytes).map_err(|e| e.to_string())?;
    let mut items: Vec<(u64, Item)> = vec![];
    let mut title: Option<String> = None;

    for (ti, track) in smf.tracks.iter().enumerate() {
        let mut tick = 0u64;
        for ev in track {
            tick += ev.delta.as_int() as u64;
            match &ev.kind {
                TrackEventKind::Meta(MetaMessage::Tempo(t)) => {
                    items.push((tick, Item::Tempo(t.as_int())))
                }
                TrackEventKind::Meta(MetaMessage::TrackName(b)) if ti == 0 && title.is_none() => {
                    let s = String::from_utf8_lossy(b).trim().to_string();
                    if !s.is_empty() {
                        title = Some(s);
                    }
                }
                TrackEventKind::SysEx(data) => {
                    let mut b = vec![0xF0];
                    b.extend_from_slice(data);
                    if b.last() != Some(&0xF7) {
                        b.push(0xF7);
                    }
                    items.push((tick, Item::Msg(b)));
                }
                TrackEventKind::Escape(data) => items.push((tick, Item::Msg(data.to_vec()))),
                TrackEventKind::Midi { channel, message } => {
                    let ch = channel.as_int();
                    if let Some(live) = ev.kind.as_live_event() {
                        let mut buf = Vec::new();
                        if live.write(&mut buf).is_ok() {
                            items.push((tick, Item::Msg(buf)));
                        }
                    }
                    match message {
                        MidiMessage::NoteOn { key, vel } if vel.as_int() > 0 => {
                            items.push((tick, Item::On(ch, key.as_int(), vel.as_int())))
                        }
                        MidiMessage::NoteOn { key, .. } | MidiMessage::NoteOff { key, .. } => {
                            items.push((tick, Item::Off(ch, key.as_int())))
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
    }
    items.sort_by_key(|i| i.0); // stable

    let mut us_per_beat = 500_000u32;
    let secs_per_tick = |upb: u32| -> f64 {
        match smf.header.timing {
            Timing::Metrical(t) => upb as f64 / 1e6 / t.as_int().max(1) as f64,
            Timing::Timecode(fps, sub) => 1.0 / (fps.as_f32() as f64 * sub.max(1) as f64),
        }
    };
    let (mut cur_tick, mut cur_sec) = (0u64, 0.0f64);
    let mut notes: Vec<Note> = vec![];
    let mut events: Vec<(f64, Vec<u8>)> = vec![];
    let mut open: HashMap<(u8, u8), Vec<usize>> = HashMap::new();

    for (tick, item) in items {
        cur_sec += (tick - cur_tick) as f64 * secs_per_tick(us_per_beat);
        cur_tick = tick;
        match item {
            Item::Tempo(t) => us_per_beat = t,
            Item::Msg(b) => events.push((cur_sec, b)),
            Item::On(ch, k, v) => {
                notes.push(Note { start: cur_sec, end: f64::NAN, pitch: k, ch, vel: v });
                open.entry((ch, k)).or_default().push(notes.len() - 1);
            }
            Item::Off(ch, k) => {
                if let Some(v) = open.get_mut(&(ch, k)) {
                    if !v.is_empty() {
                        let i = v.remove(0);
                        notes[i].end = cur_sec;
                    }
                }
            }
        }
    }
    let length = cur_sec;
    for n in notes.iter_mut() {
        if n.end.is_nan() {
            n.end = length;
        }
    }
    notes.sort_by(|a, b| a.start.partial_cmp(&b.start).unwrap_or(std::cmp::Ordering::Equal));
    // the keyboard range ignores the drum channel (its "pitches" are instrument numbers)
    let (mn, mx) = notes
        .iter()
        .filter(|n| n.ch != 9)
        .fold((127u8, 0u8), |(a, b), n| (a.min(n.pitch), b.max(n.pitch)));
    let (mn, mx) = if mx < mn { (48, 84) } else { (mn, mx) };
    let has_drums = notes.iter().any(|n| n.ch == 9);
    let mut lo = (mn / 12) * 12;
    let mut hi = ((mx / 12) * 12 + 11).min(127);
    while hi - lo < 47 {
        if lo >= 12 {
            lo -= 12
        }
        if hi + 12 <= 127 {
            hi += 12
        }
        if lo < 12 && hi + 12 > 127 {
            break;
        }
    }
    Ok(MidiScore { notes, events, length, title, lo, hi, has_drums })
}

pub fn note_name(p: u8) -> String {
    const N: [&str; 12] = ["C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B"];
    format!("{}{}", N[(p % 12) as usize], p as i32 / 12 - 1)
}
pub fn is_black(p: u8) -> bool {
    matches!(p % 12, 1 | 3 | 6 | 8 | 10)
}

// ---------------------------------------------------------------- playback

struct Shared {
    pos: AtomicU64,
    paused: AtomicBool,
    stop: AtomicBool,
    finished: AtomicBool,
    seek: Mutex<Option<f64>>,
    vol: AtomicU32, // 0..=1000
    error: Mutex<Option<String>>,
}

pub struct MidiPlayer {
    sh: Arc<Shared>,
    th: Option<JoinHandle<()>>,
}

impl MidiPlayer {
    pub fn start(score: Arc<MidiScore>, vol: f32) -> Self {
        let sh = Arc::new(Shared {
            pos: AtomicU64::new(0f64.to_bits()),
            paused: AtomicBool::new(false),
            stop: AtomicBool::new(false),
            finished: AtomicBool::new(false),
            seek: Mutex::new(None),
            vol: AtomicU32::new((vol * 1000.0) as u32),
            error: Mutex::new(None),
        });
        let s2 = sh.clone();
        let th = thread::spawn(move || run_impl(score, s2));
        Self { sh, th: Some(th) }
    }
    pub fn pos(&self) -> f64 {
        f64::from_bits(self.sh.pos.load(Relaxed))
    }
    pub fn is_paused(&self) -> bool {
        self.sh.paused.load(Relaxed)
    }
    pub fn toggle(&self) {
        self.sh.paused.fetch_xor(true, Relaxed);
    }
    pub fn seek(&self, t: f64) {
        *self.sh.seek.lock().unwrap_or_else(|e| e.into_inner()) = Some(t.max(0.0));
    }
    pub fn set_volume(&self, v: f32) {
        self.sh.vol.store((v * 1000.0) as u32, Relaxed);
    }
    pub fn finished(&self) -> bool {
        self.sh.finished.load(Relaxed)
    }
    pub fn take_error(&self) -> Option<String> {
        self.sh.error.lock().unwrap_or_else(|e| e.into_inner()).take()
    }
}
impl Drop for MidiPlayer {
    fn drop(&mut self) {
        self.sh.stop.store(true, Relaxed);
        if let Some(t) = self.th.take() {
            let _ = t.join();
        }
    }
}

fn is_note_msg(b: &[u8]) -> bool {
    b.first().map_or(false, |s| matches!(s & 0xF0, 0x80 | 0x90))
}

#[cfg(not(target_os = "android"))]
fn run_impl(score: Arc<MidiScore>, sh: Arc<Shared>) {
    let fail = |m: String| {
        *sh.error.lock().unwrap_or_else(|e| e.into_inner()) = Some(m);
        sh.finished.store(true, Relaxed);
    };
    let out = match midir::MidiOutput::new("GlassAmp") {
        Ok(o) => o,
        Err(e) => return fail(format!("MIDI init failed: {e}")),
    };
    let ports = out.ports();
    // Windows: "Microsoft GS Wavetable Synth". Linux: a software synth such as FluidSynth/TiMidity
    // (must be running; see README). Skip the useless "Midi Through" loopback port.
    let name_of = |p: &midir::MidiOutputPort| out.port_name(p).unwrap_or_default().to_lowercase();
    let prefer = ["microsoft gs", "fluid", "timidity", "wavetable", "synth", "general midi", "qsynth"];
    let port = ports
        .iter()
        .find(|p| {
            let n = name_of(p);
            prefer.iter().any(|k| n.contains(k))
        })
        .or_else(|| ports.iter().find(|p| !name_of(p).contains("through")))
        .or(ports.first());
    let Some(port) = port else {
        return fail(if cfg!(windows) {
            "No MIDI output device found".into()
        } else {
            "No MIDI synth found. Start FluidSynth or TiMidity first (see README).".to_string()
        });
    };
    let mut conn = match out.connect(port, "glassamp") {
        Ok(c) => c,
        Err(e) => return fail(format!("MIDI connect failed: {e}")),
    };
    let all_off = |c: &mut midir::MidiOutputConnection| {
        for ch in 0..16u8 {
            let _ = c.send(&[0xB0 | ch, 123, 0]);
            let _ = c.send(&[0xB0 | ch, 120, 0]);
        }
    };

    // Put the synth into a known General MIDI state first. Without this, drum/bank settings of the
    // previously played file linger and the percussion channel can come out silent or wrong.
    let _ = conn.send(&[0xF0, 0x7E, 0x7F, 0x09, 0x01, 0xF7]);
    thread::sleep(Duration::from_millis(120));
    for ch in 0..16u8 {
        let _ = conn.send(&[0xB0 | ch, 121, 0]); // reset all controllers
    }
    let ev = &score.events;
    let (mut idx, mut offset) = (0usize, 0.0f64);
    let mut base = Instant::now();
    let mut paused = false;
    let mut last_vol = u32::MAX;
    loop {
        if sh.stop.load(Relaxed) {
            break;
        }
        let v = sh.vol.load(Relaxed);
        if v != last_vol {
            last_vol = v;
            let val = ((v as f32 / 1000.0) * 16383.0) as u16;
            let _ = conn.send(&[0xF0, 0x7F, 0x7F, 0x04, 0x01, (val & 0x7F) as u8, ((val >> 7) & 0x7F) as u8, 0xF7]);
        }
        let seek = sh.seek.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(t) = seek {
            all_off(&mut conn);
            idx = ev.partition_point(|e| e.0 < t);
            for e in &ev[..idx] {
                if !is_note_msg(&e.1) {
                    let _ = conn.send(&e.1);
                }
            }
            offset = t;
            base = Instant::now();
            sh.finished.store(false, Relaxed);
        }
        let want = sh.paused.load(Relaxed);
        if want != paused {
            paused = want;
            if paused {
                offset += base.elapsed().as_secs_f64();
                all_off(&mut conn);
            } else {
                base = Instant::now();
            }
        }
        if paused || sh.finished.load(Relaxed) {
            sh.pos.store(offset.to_bits(), Relaxed);
            thread::sleep(Duration::from_millis(10));
            continue;
        }
        let now = offset + base.elapsed().as_secs_f64();
        while idx < ev.len() && ev[idx].0 <= now {
            let _ = conn.send(&ev[idx].1);
            idx += 1;
        }
        sh.pos.store(now.min(score.length).to_bits(), Relaxed);
        if idx >= ev.len() && now >= score.length + 0.4 {
            all_off(&mut conn);
            offset = score.length;
            sh.finished.store(true, Relaxed);
        }
        thread::sleep(Duration::from_millis(2));
    }
    all_off(&mut conn);
}

#[cfg(target_os = "android")]
fn run_impl(_score: Arc<MidiScore>, sh: Arc<Shared>) {
    *sh.error.lock().unwrap_or_else(|e| e.into_inner()) = Some("MIDI playback isn't available on Android yet".into());
    sh.finished.store(true, Relaxed);
}
