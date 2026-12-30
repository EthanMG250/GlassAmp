//! Visualizer data: a lock-light tap on the audio thread + an FFT analyzer (own radix-2 FFT, no extra
//! crate). MIDI has no PCM, so for MIDI the same bars/wave are synthesised from the notes that sound.
use crate::midi::MidiScore;
use std::sync::{
    atomic::{AtomicBool, Ordering::Relaxed},
    Mutex,
};

const RING: usize = 8192;
pub const FFT_N: usize = 4096;
const WAVE_POINTS: usize = 256;
const ENV_POINTS: usize = 180;
const SEIS_POINTS: usize = 240;

struct Ring {
    buf: Vec<f32>,
    pos: usize,
    rate: u32,
}

/// Shared between the audio thread (writer, batches of 512 mono samples) and the UI (reader).
pub struct VizTap {
    pub enabled: AtomicBool,
    ring: Mutex<Ring>,
}
impl VizTap {
    pub fn new() -> Self {
        Self { enabled: AtomicBool::new(false), ring: Mutex::new(Ring { buf: vec![0.0; RING], pos: 0, rate: 44_100 }) }
    }
    pub fn push(&self, mono: &[f32], rate: u32) {
        let mut r = self.ring.lock().unwrap_or_else(|e| e.into_inner());
        r.rate = rate;
        for &x in mono {
            let p = r.pos;
            r.buf[p] = x;
            r.pos = (p + 1) % RING;
        }
    }
    /// Copies the newest `out.len()` samples (oldest first). Returns the sample rate.
    pub fn snapshot(&self, out: &mut [f32]) -> u32 {
        let r = self.ring.lock().unwrap_or_else(|e| e.into_inner());
        let n = out.len().min(RING);
        for i in 0..n {
            out[n - 1 - i] = r.buf[(r.pos + RING - 1 - i) % RING];
        }
        r.rate
    }
}

pub struct Analyzer {
    win: Vec<f32>,
    cos: Vec<f32>,
    sin: Vec<f32>,
    rev: Vec<usize>,
    re: Vec<f32>,
    im: Vec<f32>,
    samples: Vec<f32>,
    pub bars: Vec<f32>,
    pub peaks: Vec<f32>,
    pub wave: Vec<f32>,
    /// min/max envelope of the last ~85 ms, for the Waveform style
    pub env: Vec<(f32, f32)>,
    /// loudness history, newest last, for the Seismograph style
    pub seis: Vec<f32>,
    flip: bool,
}

fn fft(re: &mut [f32], im: &mut [f32], cos: &[f32], sin: &[f32], rev: &[usize]) {
    let n = re.len();
    for i in 0..n {
        let j = rev[i];
        if j > i {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let half = len / 2;
        let step = n / len;
        let mut i = 0;
        while i < n {
            for j in 0..half {
                let wr = cos[j * step];
                let wi = -sin[j * step];
                let (a, b) = (i + j, i + j + half);
                let tr = re[b] * wr - im[b] * wi;
                let ti = re[b] * wi + im[b] * wr;
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
            }
            i += len;
        }
        len <<= 1;
    }
}

impl Analyzer {
    pub fn new() -> Self {
        let n = FFT_N;
        let bits = n.trailing_zeros();
        let tau = std::f32::consts::TAU;
        Self {
            win: (0..n).map(|i| 0.5 - 0.5 * (tau * i as f32 / (n as f32 - 1.0)).cos()).collect(),
            cos: (0..n / 2).map(|k| (tau * k as f32 / n as f32).cos()).collect(),
            sin: (0..n / 2).map(|k| (tau * k as f32 / n as f32).sin()).collect(),
            rev: (0..n).map(|i| i.reverse_bits() >> (usize::BITS - bits)).collect(),
            re: vec![0.0; n],
            im: vec![0.0; n],
            samples: vec![0.0; n],
            bars: vec![],
            peaks: vec![],
            wave: vec![0.0; WAVE_POINTS],
            env: vec![(0.0, 0.0); ENV_POINTS],
            seis: vec![0.0; SEIS_POINTS],
            flip: false,
        }
    }

    /// Adds one seismograph reading; the sign alternates so the trace zig-zags like a pen.
    fn push_seis(&mut self, v: f32) {
        self.flip = !self.flip;
        let v = v.clamp(0.0, 1.0);
        self.seis.remove(0);
        self.seis.push(if self.flip { v } else { -v });
    }

    fn ensure(&mut self, n: usize) {
        if self.bars.len() != n {
            self.bars = vec![0.0; n];
            self.peaks = vec![0.0; n];
        }
    }

    /// Smoothing shared by PCM and MIDI: fast attack, adjustable fall, slowly dropping peak caps.
    fn settle(&mut self, target: &[f32], smooth: f32, dt: f32) {
        let attack = 1.0 - 0.25f32.powf(dt * 60.0);
        let fall = (0.55 + 0.4 * smooth.clamp(0.0, 1.0)).clamp(0.5, 0.97).powf(dt * 60.0);
        for i in 0..self.bars.len() {
            let t = target[i];
            if t > self.bars[i] {
                self.bars[i] += (t - self.bars[i]) * attack;
            } else {
                self.bars[i] = self.bars[i] * fall + t * (1.0 - fall);
            }
            self.peaks[i] = (self.peaks[i] - dt * 0.35).max(self.bars[i]);
        }
    }

    pub fn update_pcm(&mut self, tap: &VizTap, playing: bool, nbars: usize, gain_db: f32, smooth: f32, dt: f32) {
        self.ensure(nbars);
        let rate = tap.snapshot(&mut self.samples) as f32;
        let mut target = vec![0.0f32; nbars];
        if playing {
            for i in 0..FFT_N {
                self.re[i] = self.samples[i] * self.win[i];
                self.im[i] = 0.0;
            }
            fft(&mut self.re, &mut self.im, &self.cos, &self.sin, &self.rev);
            let n = FFT_N as f32;
            let mag = |k: usize| -> f32 {
                let k = k.min(FFT_N / 2 - 1);
                (self.re[k] * self.re[k] + self.im[k] * self.im[k]).sqrt() / (n / 4.0)
            };
            let fmin = 30.0f32;
            let fmax = 16_000.0f32.min(rate * 0.5 * 0.95);
            let ratio = fmax / fmin;
            for i in 0..nbars {
                let f0 = fmin * ratio.powf(i as f32 / nbars as f32);
                let f1 = fmin * ratio.powf((i + 1) as f32 / nbars as f32);
                let (b0, b1) = (f0 * n / rate, f1 * n / rate);
                let m = if b1 - b0 < 1.0 {
                    let c = (b0 + b1) * 0.5;
                    let k = c.floor() as usize;
                    let fr = c - k as f32;
                    mag(k) * (1.0 - fr) + mag(k + 1) * fr
                } else {
                    (b0.floor() as usize..=b1.ceil() as usize).map(|k| mag(k)).fold(0.0, f32::max)
                };
                let fc = (f0 * f1).sqrt();
                // +3 dB/octave tilt so highs aren't flat-lined, then user sensitivity
                let db = 20.0 * m.max(1e-9).log10() + 3.0 * (fc / 500.0).log2() + gain_db;
                target[i] = (((db + 72.0) / 62.0).clamp(0.0, 1.0)).powf(1.15);
            }
            // oscilloscope: start at a rising zero crossing so the trace holds still
            let base = FFT_N - 1024;
            let mut start = 0;
            for i in 0..512 {
                if self.samples[base + i] < 0.0 && self.samples[base + i + 1] >= 0.0 {
                    start = i;
                    break;
                }
            }
            let lin = 10f32.powf(gain_db / 20.0) * 1.6;
            for k in 0..WAVE_POINTS {
                self.wave[k] = (self.samples[base + start + k * 2] * lin).clamp(-1.0, 1.0);
            }
            // envelope: min/max of each slice of the newest 4096 samples
            let per = FFT_N / ENV_POINTS;
            let off = FFT_N - per * ENV_POINTS;
            for k in 0..ENV_POINTS {
                let sl = &self.samples[off + k * per..off + (k + 1) * per];
                let (lo, hi) = sl.iter().fold((0.0f32, 0.0f32), |(a, b), &x| (a.min(x), b.max(x)));
                self.env[k] = ((lo * lin).clamp(-1.0, 1.0), (hi * lin).clamp(-1.0, 1.0));
            }
            // seismograph: one reading per frame, the peak of the samples since the last frame
            let fresh = ((rate * dt) as usize).clamp(1, FFT_N);
            let pk = self.samples[FFT_N - fresh..].iter().fold(0.0f32, |a, &x| a.max(x.abs()));
            self.push_seis(pk * lin);
        } else {
            for w in self.wave.iter_mut() {
                *w *= 0.85;
            }
            for e in self.env.iter_mut() {
                *e = (e.0 * 0.85, e.1 * 0.85);
            }
            self.push_seis(0.0);
        }
        self.settle(&target, smooth, dt);
    }

    /// MIDI: bars from the sounding notes (fundamental + 3 harmonics, drums as broadband hits).
    pub fn update_midi(&mut self, score: &MidiScore, pos: f64, playing: bool, nbars: usize, gain_db: f32, smooth: f32, dt: f32) {
        self.ensure(nbars);
        let mut target = vec![0.0f32; nbars];
        let (fmin, fmax) = (30.0f32, 16_000.0f32);
        let lr = (fmax / fmin).ln();
        let lin = 10f32.powf(gain_db / 20.0);
        let mut tones: Vec<(f32, f32)> = vec![];
        if playing {
            let first = score.notes.partition_point(|n| n.start < pos - 12.0);
            for n in &score.notes[first..] {
                if n.start > pos {
                    break;
                }
                let age = (pos - n.start) as f32;
                let vel = n.vel as f32 / 127.0;
                if n.ch == 9 {
                    if age < 0.12 {
                        let e = vel * (1.0 - age / 0.12);
                        let (a, b) = if n.pitch <= 40 { (0.0, 0.18) } else if (42..=46).contains(&n.pitch) { (0.72, 1.0) } else { (0.25, 0.7) };
                        for (i, t) in target.iter_mut().enumerate() {
                            let x = i as f32 / nbars as f32;
                            if x >= a && x <= b {
                                *t += e * 0.8;
                            }
                        }
                    }
                    continue;
                }
                let held = n.end > pos;
                let rel = if held { 0.0 } else { (pos - n.end) as f32 };
                if rel > 0.35 {
                    continue;
                }
                let env = if held { 0.35 + 0.65 * (-age * 1.6).exp() } else { 0.35 * (1.0 - rel / 0.35) };
                let amp = vel * env;
                let f = 440.0 * 2f32.powf((n.pitch as f32 - 69.0) / 12.0);
                if tones.len() < 14 {
                    tones.push((f, amp));
                }
                for (h, wt) in [(1.0f32, 1.0f32), (2.0, 0.5), (3.0, 0.28), (4.0, 0.15)] {
                    let fh = f * h;
                    if fh < fmin || fh > fmax {
                        continue;
                    }
                    let bar = (fh / fmin).ln() / lr * nbars as f32;
                    let (b0, b1) = ((bar - 2.0).floor().max(0.0) as usize, ((bar + 2.0).ceil() as usize).min(nbars.saturating_sub(1)));
                    for b in b0..=b1 {
                        let d = b as f32 + 0.5 - bar;
                        target[b] += amp * wt * (-d * d / 1.28).exp() * 0.9;
                    }
                }
            }
        }
        for t in target.iter_mut() {
            *t = (*t * lin).clamp(0.0, 1.0);
        }
        for k in 0..WAVE_POINTS {
            let tt = k as f32 / WAVE_POINTS as f32 * 0.012;
            let sum: f32 = tones.iter().map(|(f, a)| a * (std::f32::consts::TAU * f * tt).sin()).sum();
            self.wave[k] = (sum * 0.35 * lin).clamp(-1.0, 1.0);
        }
        let per = WAVE_POINTS as f32 / ENV_POINTS as f32;
        for k in 0..ENV_POINTS {
            let w = self.wave[((k as f32 * per) as usize).min(WAVE_POINTS - 1)].abs();
            self.env[k] = (-w, w);
        }
        let pk = self.wave.iter().fold(0.0f32, |a, &x| a.max(x.abs()));
        self.push_seis(if playing { pk } else { 0.0 });
        self.settle(&target, smooth, dt);
    }
}
