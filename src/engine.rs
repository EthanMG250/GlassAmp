//! Audio engine: our own decoder on Symphonia (+ pure-Rust Opus) feeding rodio's output.
//! Why not rodio's decoder: it can't seek FLAC/Ogg (no byte length), has no Opus and
//! can panic on some M4A files. Every call into a codec is wrapped in `guard`, so a bad
//! file can never take the app down.
use opus_decoder::OpusDecoder;
use rodio::{OutputStream, OutputStreamHandle, Sink, Source};
use std::{
    fs::File,
    path::Path,
    sync::{
        atomic::{AtomicU64, Ordering::Relaxed},
        Arc,
    },
    time::Duration,
};
use symphonia::core::{
    audio::SampleBuffer,
    codecs::{Decoder, DecoderOptions, CODEC_TYPE_NULL, CODEC_TYPE_OPUS},
    errors::Error as SymErr,
    formats::{FormatOptions, FormatReader, SeekMode, SeekTo},
    io::MediaSourceStream,
    meta::MetadataOptions,
    probe::Hint,
    units::{Time, TimeBase},
};

use crate::eq::{EqDsp, EqParams, BANDS};
use crate::platform::guard;
use crate::viz::VizTap;

const NONE: u64 = u64::MAX;

enum Dec {
    Sym(Box<dyn Decoder>),
    Opus { dec: OpusDecoder, ch: usize },
    /// ANCLE `.ancl`: container read in Rust, packets decoded by libancle (see ancle.rs).
    #[cfg(not(target_os = "android"))]
    Ancl(crate::ancle::AnclDecoder),
    /// ANLE `.anne`: decoded by the `anle` tool through a pipe (see anle.rs).
    #[cfg(not(target_os = "android"))]
    Anne(crate::anle::AnneDecoder),
}

struct Core {
    format: Option<Box<dyn FormatReader>>, // None for formats Symphonia doesn't demux (.ancl)
    dec: Dec,
    track_id: u32,
    time_base: Option<TimeBase>,
    rate: u32,
    channels: u16,
    sbuf: Option<SampleBuffer<f32>>,
    buf: Vec<f32>,
    idx: usize,
    skip_frames: usize,
    base_ms: u64,
    delivered: u64, // samples handed out since base_ms
}

fn new_opus(ch: usize) -> Result<OpusDecoder, String> {
    let r = if ch <= 1 { OpusDecoder::new(48_000, 1) } else { OpusDecoder::new(48_000, 2) };
    r.map_err(|e| format!("Opus decoder: {e:?}"))
}

impl Core {
    #[cfg(not(target_os = "android"))]
    fn open_ext(path: &Path) -> Result<Core, String> {
        let (dec, rate, channels) = if crate::model::ext(path) == "anne" {
            let d = crate::anle::AnneDecoder::open(path)?;
            let (r, c) = (d.rate, d.channels);
            (Dec::Anne(d), r, c)
        } else {
            let d = crate::ancle::AnclDecoder::open(path)?;
            let (r, c) = (d.rate, d.channels);
            (Dec::Ancl(d), r, c)
        };
        let mut core = Core {
            format: None,
            dec,
            track_id: 0,
            time_base: None,
            rate,
            channels,
            sbuf: None,
            buf: vec![],
            idx: 0,
            skip_frames: 0,
            base_ms: 0,
            delivered: 0,
        };
        if !core.refill() {
            return Err("The file contains no decodable audio".into());
        }
        Ok(core)
    }

    fn open(path: &Path) -> Result<Core, String> {
        #[cfg(not(target_os = "android"))]
        if matches!(crate::model::ext(path).as_str(), "ancl" | "anne") {
            return Self::open_ext(path);
        }
        let file = File::open(path).map_err(|e| e.to_string())?;
        // `File` is a seekable MediaSource that knows its byte length => FLAC/Ogg/M4A seeking works.
        let mss = MediaSourceStream::new(Box::new(file), Default::default());
        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(ext);
        }
        let probed = symphonia::default::get_probe()
            .format(&hint, mss, &FormatOptions { enable_gapless: true, ..Default::default() }, &MetadataOptions::default())
            .map_err(|e| format!("Unsupported or damaged file ({e})"))?;
        let format = probed.format;
        let track = format
            .tracks()
            .iter()
            .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            .ok_or_else(|| "No audio track found".to_string())?;
        let params = track.codec_params.clone();
        let track_id = track.id;
        let (dec, rate, channels, skip) = if params.codec == CODEC_TYPE_OPUS {
            let head = params.extra_data.as_deref().unwrap_or(&[]);
            let ch = if head.len() > 9 { head[9] as usize } else { 2 };
            let preskip = if head.len() > 11 { u16::from_le_bytes([head[10], head[11]]) as usize } else { 312 };
            if ch > 2 {
                return Err("Multichannel Opus isn't supported yet".into());
            }
            (Dec::Opus { dec: new_opus(ch)?, ch: ch.max(1) }, 48_000u32, ch.max(1) as u16, preskip)
        } else {
            let d = symphonia::default::get_codecs()
                .make(&params, &DecoderOptions::default())
                .map_err(|e| format!("No decoder for this codec ({e})"))?;
            (Dec::Sym(d), params.sample_rate.unwrap_or(44_100), params.channels.map_or(2, |c| c.count() as u16), 0)
        };
        let mut core = Core {
            format: Some(format),
            dec,
            track_id,
            time_base: params.time_base,
            rate,
            channels,
            sbuf: None,
            buf: vec![],
            idx: 0,
            skip_frames: skip,
            base_ms: 0,
            delivered: 0,
        };
        if !core.refill() {
            return Err("The file contains no decodable audio".into());
        }
        Ok(core)
    }

    /// Decode the next packet(s) into `buf`. false = end of stream / unrecoverable.
    fn refill(&mut self) -> bool {
        self.buf.clear();
        self.idx = 0;
        #[cfg(not(target_os = "android"))]
        match &mut self.dec {
            Dec::Ancl(d) => return guard(|| d.decode_into(&mut self.buf)).unwrap_or(false),
            Dec::Anne(d) => return guard(|| d.decode_into(&mut self.buf)).unwrap_or(false),
            _ => {}
        }
        let Some(format) = self.format.as_mut() else { return false };
        let mut guard_count = 0;
        loop {
            guard_count += 1;
            if guard_count > 4000 {
                return false;
            }
            let pkt = match guard(|| format.next_packet()) {
                Some(Ok(p)) => p,
                _ => return false,
            };
            if pkt.track_id() != self.track_id {
                continue;
            }
            let ok = match &mut self.dec {
                Dec::Sym(d) => match guard(|| d.decode(&pkt)) {
                    Some(Ok(audio)) => {
                        let spec = *audio.spec();
                        let cap = audio.capacity() as u64;
                        if self.sbuf.as_ref().map_or(true, |b| (b.capacity() as u64) < cap * spec.channels.count() as u64) {
                            self.sbuf = Some(SampleBuffer::<f32>::new(cap, spec));
                        }
                        let sb = self.sbuf.as_mut().unwrap();
                        sb.copy_interleaved_ref(audio);
                        self.rate = spec.rate;
                        self.channels = spec.channels.count() as u16;
                        self.buf.extend_from_slice(sb.samples());
                        true
                    }
                    Some(Err(SymErr::DecodeError(_))) => false, // skip a bad packet, keep going
                    _ => return false,
                },
                Dec::Opus { dec, ch } => {
                    let mut out = vec![0f32; 5760 * 2];
                    match guard(|| dec.decode_float(pkt.buf(), &mut out, false)) {
                        Some(Ok(n)) => {
                            self.buf.extend_from_slice(&out[..n * *ch]);
                            true
                        }
                        Some(Err(_)) => false,
                        None => return false,
                    }
                }
                #[cfg(not(target_os = "android"))]
                Dec::Ancl(_) | Dec::Anne(_) => unreachable!(),
            };
            if !ok || self.buf.is_empty() {
                continue;
            }
            if self.skip_frames > 0 {
                let ch = self.channels.max(1) as usize;
                let drop = (self.skip_frames * ch).min(self.buf.len());
                self.buf.drain(..drop);
                self.skip_frames -= drop / ch;
                if self.buf.is_empty() {
                    continue;
                }
            }
            return true;
        }
    }

    fn seek(&mut self, secs: f64) {
        #[cfg(not(target_os = "android"))]
        let ext = match &mut self.dec {
            Dec::Ancl(d) => {
                let _ = guard(|| d.seek(secs));
                true
            }
            Dec::Anne(d) => {
                let _ = guard(|| d.seek(secs));
                true
            }
            _ => false,
        };
        #[cfg(not(target_os = "android"))]
        if ext {
            self.skip_frames = 0;
            self.buf.clear();
            self.idx = 0;
            self.base_ms = (secs.max(0.0) * 1000.0) as u64;
            self.delivered = 0;
            return;
        }
        let Some(format) = self.format.as_mut() else { return };
        let time = Time::from(secs.max(0.0));
        let r = guard(|| format.seek(SeekMode::Accurate, SeekTo::Time { time, track_id: Some(self.track_id) }));
        let Some(Ok(seeked)) = r else { return };
        match &mut self.dec {
            Dec::Sym(d) => d.reset(),
            Dec::Opus { dec, ch } => {
                if let Ok(n) = new_opus(*ch) {
                    *dec = n;
                }
            }
            #[cfg(not(target_os = "android"))]
            Dec::Ancl(_) | Dec::Anne(_) => {}
        }
        // the demuxer lands on the packet *before* the target: drop the lead-in
        self.skip_frames = 0;
        if let Some(tb) = self.time_base {
            let lead = tb.calc_time(seeked.required_ts.saturating_sub(seeked.actual_ts));
            self.skip_frames = ((lead.seconds as f64 + lead.frac) * self.rate as f64) as usize;
        }
        self.buf.clear();
        self.idx = 0;
        self.base_ms = (secs * 1000.0) as u64;
        self.delivered = 0;
    }
}

pub struct SymSource {
    core: Core,
    pos_ms: Arc<AtomicU64>,
    seek_ms: Arc<AtomicU64>,
    total: Option<Duration>,
    tick: u32,
    eq: EqDsp,
    tap: Arc<VizTap>,
    viz_buf: Vec<f32>,
    viz_acc: f32,
}

impl SymSource {
    fn open(path: &Path, pos_ms: Arc<AtomicU64>, seek_ms: Arc<AtomicU64>, eq: Arc<EqParams>, tap: Arc<VizTap>) -> Result<Self, String> {
        let core = Core::open(path)?;
        let eq = EqDsp::new(eq, core.rate, core.channels as usize);
        // duration is taken from the tags (lofty) by the library, not needed here
        Ok(Self { core, pos_ms, seek_ms, total: None, tick: 0, eq, tap, viz_buf: Vec::with_capacity(600), viz_acc: 0.0 })
    }
    fn publish(&self) {
        let c = &self.core;
        let ch = c.channels.max(1) as u64;
        let ms = c.base_ms + c.delivered / ch * 1000 / c.rate.max(1) as u64;
        self.pos_ms.store(ms, Relaxed);
    }
}

impl Iterator for SymSource {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.core.idx >= self.core.buf.len() {
            let req = self.seek_ms.swap(NONE, Relaxed);
            if req != NONE {
                self.core.seek(req as f64 / 1000.0);
                self.publish();
            }
            if self.core.idx >= self.core.buf.len() && !self.core.refill() {
                self.publish();
                return None;
            }
            self.eq.sync(self.core.rate, self.core.channels as usize);
        }
        let ch = self.core.channels.max(1) as usize;
        let v = self.eq.process(self.core.buf[self.core.idx], self.core.idx % ch);
        if self.tap.enabled.load(Relaxed) {
            // downmix to mono in batches of 512 frames for the visualizer (zero cost when it is off)
            self.viz_acc += v;
            if self.core.idx % ch == ch - 1 {
                self.viz_buf.push(self.viz_acc / ch as f32);
                self.viz_acc = 0.0;
                if self.viz_buf.len() >= 512 {
                    self.tap.push(&self.viz_buf, self.core.rate);
                    self.viz_buf.clear();
                }
            }
        }
        self.core.idx += 1;
        self.core.delivered += 1;
        self.tick = self.tick.wrapping_add(1);
        if self.tick & 1023 == 0 {
            self.publish();
        }
        Some(v)
    }
}

impl Source for SymSource {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        self.core.channels
    }
    fn sample_rate(&self) -> u32 {
        self.core.rate
    }
    fn total_duration(&self) -> Option<Duration> {
        self.total
    }
}

/// Opens the default output device at `rate` Hz and `channels` channels when the device takes
/// them, so rodio doesn't have to resample. rodio's own converter is linear interpolation, which
/// adds audible noise and aliasing; PipeWire / PulseAudio / WASAPI resample far better if the
/// device runs at another rate. Falls back to the device's default format.
fn open_output(rate: u32, channels: u16) -> Option<(OutputStream, OutputStreamHandle, u32, u16)> {
    use rodio::cpal::traits::{DeviceTrait, HostTrait};
    let dev = rodio::cpal::default_host().default_output_device();
    if let Some(dev) = &dev {
        if let Ok(cfgs) = dev.supported_output_configs() {
            let mut fits: Vec<_> = cfgs
                .filter(|c| c.min_sample_rate().0 <= rate && rate <= c.max_sample_rate().0)
                .filter(|c| c.channels() == channels || c.channels() == 2)
                .collect();
            // exact channel count first, then float output (no extra quantisation)
            fits.sort_by_key(|c| (c.channels() != channels, c.sample_format() != rodio::cpal::SampleFormat::F32));
            for c in fits {
                let ch = c.channels();
                let cfg = c.with_sample_rate(rodio::cpal::SampleRate(rate));
                if let Ok((st, h)) = OutputStream::try_from_device_config(dev, cfg) {
                    return Some((st, h, rate, ch));
                }
            }
        }
    }
    let (st, h) = OutputStream::try_default().ok()?;
    let (r, c) = dev
        .and_then(|d| d.default_output_config().ok())
        .map_or((0, 0), |c| (c.sample_rate().0, c.channels()));
    Some((st, h, r, c))
}

pub struct Engine {
    _stream: OutputStream,
    handle: OutputStreamHandle,
    out_rate: u32,
    out_channels: u16,
    sink: Option<Sink>,
    pos_ms: Arc<AtomicU64>,
    seek_ms: Arc<AtomicU64>,
    eq: Arc<EqParams>,
    tap: Arc<VizTap>,
}

impl Engine {
    pub fn new() -> Option<Self> {
        let (stream, handle, out_rate, out_channels) = open_output(48_000, 2)?;
        Some(Self {
            _stream: stream,
            handle,
            out_rate,
            out_channels,
            sink: None,
            pos_ms: Arc::new(AtomicU64::new(0)),
            seek_ms: Arc::new(AtomicU64::new(NONE)),
            eq: Arc::new(EqParams::new()),
            tap: Arc::new(VizTap::new()),
        })
    }
    pub fn play(&mut self, path: &Path, vol: f32) -> Result<(), String> {
        self.stop();
        let pos = Arc::new(AtomicU64::new(0));
        let seek = Arc::new(AtomicU64::new(NONE));
        let src = guard(|| SymSource::open(path, pos.clone(), seek.clone(), self.eq.clone(), self.tap.clone()))
            .ok_or_else(|| "The decoder crashed on this file, skipped".to_string())??;
        // Follow the file's sample rate so nothing is resampled inside GlassAmp.
        let (rate, ch) = (src.core.rate, src.core.channels);
        if rate != self.out_rate || (ch != self.out_channels && ch <= 2) {
            if let Some((st, h, r, c)) = open_output(rate, ch.max(1)) {
                self._stream = st;
                self.handle = h;
                self.out_rate = r;
                self.out_channels = c;
            }
        }
        let sink = Sink::try_new(&self.handle).map_err(|e| e.to_string())?;
        sink.set_volume(vol);
        sink.append(src);
        self.sink = Some(sink);
        self.pos_ms = pos;
        self.seek_ms = seek;
        Ok(())
    }
    pub fn stop(&mut self) {
        if let Some(s) = self.sink.take() {
            s.stop();
        }
    }
    pub fn toggle(&mut self) {
        if let Some(s) = &self.sink {
            if s.is_paused() {
                s.play()
            } else {
                s.pause()
            }
        }
    }
    pub fn is_paused(&self) -> bool {
        self.sink.as_ref().map_or(true, |s| s.is_paused())
    }
    /// Playback position in seconds (shows the requested position instantly while a seek is pending).
    pub fn pos(&self) -> f64 {
        let r = self.seek_ms.load(Relaxed);
        if r != NONE {
            r as f64 / 1000.0
        } else {
            self.pos_ms.load(Relaxed) as f64 / 1000.0
        }
    }
    pub fn seek(&self, secs: f64) {
        self.seek_ms.store((secs.max(0.0) * 1000.0) as u64, Relaxed);
    }
    pub fn finished(&self) -> bool {
        self.sink.as_ref().map_or(false, |s| s.empty())
    }
    pub fn viz_tap(&self) -> Arc<VizTap> {
        self.tap.clone()
    }
    /// Live-updates the equalizer (takes effect within a few milliseconds, also mid-track).
    pub fn set_eq(&self, enabled: bool, preamp_db: f32, gains: &[f32; BANDS]) {
        self.eq.set(enabled, preamp_db, gains);
    }
    pub fn set_volume(&self, v: f32) {
        if let Some(s) = &self.sink {
            s.set_volume(v);
        }
    }
}
