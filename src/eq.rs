//! 10-band graphic equalizer (peaking biquads, RBJ cookbook) + presets + `.gaeq` files.
//! `.gaeq` = GlassAmp Equalizer: pretty JSON { format, name, preamp, gains[10] }.
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed},
        Arc,
    },
};

pub const BANDS: usize = 10;
pub const FREQS: [f32; BANDS] = [31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0];
pub const LABELS: [&str; BANDS] = ["31", "62", "125", "250", "500", "1k", "2k", "4k", "8k", "16k"];
pub const RANGE_DB: f32 = 12.0;
const Q: f32 = 1.41; // one-octave bands

// ------------------------------------------------------------------ presets
#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct EqPreset {
    pub format: String,
    pub name: String,
    pub preamp: f32,
    pub gains: Vec<f32>,
}
impl Default for EqPreset {
    fn default() -> Self {
        Self { format: "gaeq".into(), name: "Flat".into(), preamp: 0.0, gains: vec![0.0; BANDS] }
    }
}
impl EqPreset {
    /// Preamp is set automatically (lower by 60% of the biggest boost) so boosts don't clip.
    pub fn new(name: &str, g: [f32; BANDS]) -> Self {
        let peak = g.iter().cloned().fold(0.0f32, f32::max);
        Self { format: "gaeq".into(), name: name.into(), preamp: (-(peak * 0.6 * 2.0).round() / 2.0) + 0.0, gains: g.to_vec() }
    }
    pub fn gains10(&self) -> [f32; BANDS] {
        let mut out = [0.0; BANDS];
        for (i, g) in self.gains.iter().take(BANDS).enumerate() {
            out[i] = g.clamp(-RANGE_DB, RANGE_DB);
        }
        out
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(d) = path.parent() {
            fs::create_dir_all(d)?;
        }
        let s = serde_json::to_string_pretty(self).map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
        fs::write(path, s)
    }
    pub fn load(path: &Path) -> Result<Self, String> {
        let s = fs::read_to_string(path).map_err(|e| e.to_string())?;
        serde_json::from_str(&s).map_err(|e| format!("not a valid .gaeq file: {e}"))
    }
}

pub fn builtins() -> Vec<EqPreset> {
    let p = EqPreset::new;
    vec![
        EqPreset::default(),
        p("Rock", [4.0, 3.0, 2.0, -2.0, -3.0, -1.0, 2.0, 4.0, 5.0, 5.0]),
        p("Pop", [-1.0, 2.0, 4.0, 5.0, 3.0, 0.0, -1.0, -1.0, -2.0, -2.0]),
        p("Metal", [5.0, 4.0, 0.0, -2.0, -1.0, 2.0, 4.0, 5.0, 4.0, 2.0]),
        p("Hip-Hop", [6.0, 5.0, 2.0, 3.0, -1.0, -1.0, 1.0, -1.0, 2.0, 3.0]),
        p("Dance", [6.0, 5.0, 3.0, 0.0, 0.0, -3.0, -4.0, -4.0, 0.0, 0.0]),
        p("Electronic", [5.0, 4.0, 1.0, -1.0, -3.0, 1.0, 0.0, 2.0, 4.0, 5.0]),
        p("Jazz", [3.0, 2.0, 1.0, 2.0, -2.0, -2.0, 0.0, 1.0, 2.0, 3.0]),
        p("Classical", [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -3.0, -3.0, -3.0, -4.0]),
        p("Acoustic", [4.0, 4.0, 3.0, 1.0, 2.0, 2.0, 3.0, 3.0, 3.0, 2.0]),
        p("Vocal", [-3.0, -2.0, -1.0, 1.0, 3.0, 4.0, 3.0, 1.0, 0.0, -1.0]),
        p("Bass Boost", [6.0, 5.0, 4.0, 2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
        p("Treble Boost", [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 2.0, 4.0, 5.0, 6.0]),
        p("Loudness", [6.0, 4.0, 0.0, 0.0, -1.0, 0.0, -1.0, 0.0, 4.0, 2.0]),
        p("Late Night", [-4.0, -2.0, 0.0, 1.0, 2.0, 2.0, 1.0, 0.0, -2.0, -4.0]),
    ]
}

pub fn eq_dir() -> PathBuf {
    crate::platform::data_dir().join("eq")
}
pub fn list_saved() -> Vec<(String, PathBuf)> {
    let mut v: Vec<(String, PathBuf)> = fs::read_dir(eq_dir())
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.extension().map_or(false, |x| x == "gaeq"))
                .map(|p| (p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(), p))
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

// ------------------------------------------------------------ app-side state
#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct EqState {
    pub enabled: bool,
    pub preamp: f32,
    pub gains: [f32; BANDS],
    pub name: String,
}
impl Default for EqState {
    fn default() -> Self {
        Self { enabled: false, preamp: 0.0, gains: [0.0; BANDS], name: "Flat".into() }
    }
}
impl EqState {
    fn path() -> PathBuf {
        crate::platform::data_dir().join("eq_state.json")
    }
    pub fn load() -> Self {
        fs::read_to_string(Self::path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }
    pub fn save(&self) {
        let _ = fs::create_dir_all(crate::platform::data_dir());
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = fs::write(Self::path(), s);
        }
    }
    pub fn apply(&mut self, p: &EqPreset) {
        self.preamp = p.preamp.clamp(-RANGE_DB, RANGE_DB);
        self.gains = p.gains10();
        self.name = p.name.clone();
    }
    pub fn to_preset(&self, name: &str) -> EqPreset {
        EqPreset { format: "gaeq".into(), name: name.into(), preamp: self.preamp, gains: self.gains.to_vec() }
    }
}

// ----------------------------------------------------------------- the DSP
/// Shared between the UI thread (writer) and the audio thread (reader).
pub struct EqParams {
    enabled: AtomicBool,
    preamp: AtomicU32,
    gains: [AtomicU32; BANDS],
    version: AtomicU64,
}
impl EqParams {
    pub fn new() -> Self {
        Self {
            enabled: AtomicBool::new(false),
            preamp: AtomicU32::new(0f32.to_bits()),
            gains: std::array::from_fn(|_| AtomicU32::new(0f32.to_bits())),
            version: AtomicU64::new(1),
        }
    }
    pub fn set(&self, enabled: bool, preamp_db: f32, gains: &[f32; BANDS]) {
        self.enabled.store(enabled, Relaxed);
        self.preamp.store(preamp_db.to_bits(), Relaxed);
        for (a, g) in self.gains.iter().zip(gains) {
            a.store(g.to_bits(), Relaxed);
        }
        self.version.fetch_add(1, Relaxed);
    }
}

#[derive(Clone, Copy, Default)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
}

fn peaking(f0: f32, fs: f32, gain_db: f32) -> Biquad {
    let a = 10f32.powf(gain_db / 40.0);
    let w0 = 2.0 * std::f32::consts::PI * f0 / fs;
    let (s, c) = w0.sin_cos();
    let alpha = s / (2.0 * Q);
    let a0 = 1.0 + alpha / a;
    Biquad {
        b0: (1.0 + alpha * a) / a0,
        b1: (-2.0 * c) / a0,
        b2: (1.0 - alpha * a) / a0,
        a1: (-2.0 * c) / a0,
        a2: (1.0 - alpha / a) / a0,
    }
}

fn mag_db(c: &Biquad, w: f32) -> f32 {
    let (c1, s1) = (w.cos(), w.sin());
    let (c2, s2) = ((2.0 * w).cos(), (2.0 * w).sin());
    let nr = c.b0 + c.b1 * c1 + c.b2 * c2;
    let ni = -(c.b1 * s1 + c.b2 * s2);
    let dr = 1.0 + c.a1 * c1 + c.a2 * c2;
    let di = -(c.a1 * s1 + c.a2 * s2);
    10.0 * ((nr * nr + ni * ni) / (dr * dr + di * di).max(1e-12)).max(1e-12).log10()
}

/// Combined response in dB at `freq` Hz (what the curve on the EQ page draws).
pub fn response_db(gains: &[f32; BANDS], preamp: f32, freq: f32) -> f32 {
    let fs = 48_000.0;
    let w = 2.0 * std::f32::consts::PI * freq / fs;
    let mut db = preamp;
    for i in 0..BANDS {
        if gains[i].abs() > 0.05 {
            db += mag_db(&peaking(FREQS[i], fs, gains[i]), w);
        }
    }
    db
}

fn soft_clip(x: f32) -> f32 {
    let a = x.abs();
    if a <= 0.9 {
        x
    } else {
        x.signum() * (0.9 + 0.1 * ((a - 0.9) / 0.1).tanh())
    }
}

pub struct EqDsp {
    params: Arc<EqParams>,
    version: u64,
    rate: u32,
    channels: usize,
    enabled: bool,
    preamp: f32,
    coefs: [Biquad; BANDS],
    on: [bool; BANDS],
    z: Vec<[[f32; 2]; BANDS]>,
}

impl EqDsp {
    pub fn new(params: Arc<EqParams>, rate: u32, channels: usize) -> Self {
        let mut d = Self {
            params,
            version: 0,
            rate,
            channels: channels.max(1),
            enabled: false,
            preamp: 1.0,
            coefs: [Biquad::default(); BANDS],
            on: [false; BANDS],
            z: vec![[[0.0; 2]; BANDS]; channels.max(1)],
        };
        d.recompute();
        d
    }
    /// Call at packet boundaries: picks up new settings / sample-rate / channel changes.
    pub fn sync(&mut self, rate: u32, channels: usize) {
        let channels = channels.max(1);
        if channels != self.channels {
            self.channels = channels;
            self.z = vec![[[0.0; 2]; BANDS]; channels];
        }
        if rate != self.rate || self.params.version.load(Relaxed) != self.version {
            self.rate = rate;
            self.recompute();
        }
    }
    fn recompute(&mut self) {
        self.version = self.params.version.load(Relaxed);
        self.enabled = self.params.enabled.load(Relaxed);
        self.preamp = 10f32.powf(f32::from_bits(self.params.preamp.load(Relaxed)) / 20.0);
        let fs = self.rate.max(8000) as f32;
        for i in 0..BANDS {
            let g = f32::from_bits(self.params.gains[i].load(Relaxed));
            self.on[i] = g.abs() > 0.05 && FREQS[i] < fs * 0.45;
            self.coefs[i] = peaking(FREQS[i], fs, g);
        }
    }
    #[inline]
    pub fn process(&mut self, x: f32, ch: usize) -> f32 {
        if !self.enabled {
            return x;
        }
        let z = &mut self.z[ch % self.channels];
        let mut y = x * self.preamp;
        for b in 0..BANDS {
            if !self.on[b] {
                continue;
            }
            let c = &self.coefs[b];
            let out = c.b0 * y + z[b][0];
            z[b][0] = c.b1 * y - c.a1 * out + z[b][1];
            z[b][1] = c.b2 * y - c.a2 * out;
            y = out;
        }
        soft_clip(y)
    }
}
