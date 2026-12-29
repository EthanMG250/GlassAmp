//! ANCLE (`.ancl`) playback.
//!
//! The `.ancl` file (header, CRC-checked pages of packets, keyframe index) is read here in Rust;
//! each packet is decoded by **libancle**, which is loaded at run time. GlassAmp therefore builds
//! and runs without libancle, and `.ancl` files simply report "libancle not found" until it is
//! installed. Where it is looked for, in order:
//!
//! * `$ANCLE_LIB` (full path to the library),
//! * the normal library search path (`libancle.so.0` / `libancle.so`, `ancle.dll`, `libancle.dylib`),
//! * `~/.local/lib`, `/usr/local/lib`, `/usr/lib`.
//!
//! Format reference: `docs/ANCLE_BITSTREAM.md` in the VMF1/ANCLE repository.
use libloading::Library;
use std::{
    ffi::{c_char, c_int, c_void},
    path::{Path, PathBuf},
    sync::OnceLock,
};

pub const FRAME: usize = 1024;

/// Mirrors `ancle_stream_info` in `ancle.h`.
#[repr(C)]
struct StreamInfo {
    sample_rate: u32,
    channels: c_int,
    channel_mask: u32,
    pre_skip: c_int,
    total_samples: u64,
    entropy_mode: c_int,
    layers: c_int,
    keyframe_interval: c_int,
    bitrate_mode: c_int,
    nominal_bitrate: u32,
    model_id: [c_char; 64],
}

type CreateFn = unsafe extern "C" fn(*const u8, usize, *const c_char, *mut c_char, usize) -> *mut c_void;
type DestroyFn = unsafe extern "C" fn(*mut c_void);
type InfoFn = unsafe extern "C" fn(*const c_void, *mut StreamInfo) -> c_int;
type DecodeFn = unsafe extern "C" fn(*mut c_void, *const u8, usize, *mut f32, c_int, *mut c_int) -> c_int;
type SeekResetFn = unsafe extern "C" fn(*mut c_void, i64, i64);
type VersionFn = unsafe extern "C" fn() -> *const c_char;

struct Api {
    _lib: Library,
    create: CreateFn,
    destroy: DestroyFn,
    info: InfoFn,
    decode: DecodeFn,
    seek_reset: SeekResetFn,
    version: String,
}

fn candidates() -> Vec<PathBuf> {
    let mut v = vec![];
    if let Some(p) = std::env::var_os("ANCLE_LIB") {
        v.push(PathBuf::from(p));
    }
    let names: &[&str] = if cfg!(windows) {
        &["ancle.dll", "libancle.dll"]
    } else if cfg!(target_os = "macos") {
        &["libancle.0.dylib", "libancle.dylib"]
    } else {
        &["libancle.so.0", "libancle.so"]
    };
    for n in names {
        v.push(PathBuf::from(n));
    }
    let mut dirs = vec![];
    if let Some(h) = dirs::home_dir() {
        dirs.push(h.join(".local/lib"));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(d) = exe.parent() {
            dirs.push(d.to_path_buf());
        }
    }
    dirs.push("/usr/local/lib".into());
    dirs.push("/usr/lib".into());
    for d in dirs {
        for n in names {
            v.push(d.join(n));
        }
    }
    v
}

fn load() -> Result<Api, String> {
    let mut last = String::from("not found");
    for c in candidates() {
        // Safety: loading libancle runs no initialisers beyond the C++ runtime's.
        let lib = match unsafe { Library::new(&c) } {
            Ok(l) => l,
            Err(e) => {
                last = e.to_string();
                continue;
            }
        };
        unsafe {
            macro_rules! sym {
                ($n:literal, $t:ty) => {
                    match lib.get::<$t>($n) {
                        Ok(s) => *s,
                        Err(e) => {
                            last = format!("{}: {e}", c.display());
                            continue;
                        }
                    }
                };
            }
            let create = sym!(b"ancle_decoder_create\0", CreateFn);
            let destroy = sym!(b"ancle_decoder_destroy\0", DestroyFn);
            let info = sym!(b"ancle_decoder_info\0", InfoFn);
            let decode = sym!(b"ancle_decoder_decode\0", DecodeFn);
            let seek_reset = sym!(b"ancle_decoder_seek_reset\0", SeekResetFn);
            let ver = sym!(b"ancle_version\0", VersionFn);
            let version = std::ffi::CStr::from_ptr(ver()).to_string_lossy().into_owned();
            return Ok(Api { _lib: lib, create, destroy, info, decode, seek_reset, version });
        }
    }
    Err(format!("libancle not found ({last}). Install libancle, or set ANCLE_LIB to its path"))
}

fn api() -> Result<&'static Api, String> {
    static API: OnceLock<Result<Api, String>> = OnceLock::new();
    API.get_or_init(load).as_ref().map_err(|e| e.clone())
}

/// libancle's version, or why it couldn't be loaded (shown in Settings).
pub fn status() -> Result<String, String> {
    api().map(|a| a.version.clone())
}

// ---------------------------------------------------------------- .ancl container

fn get16(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}
fn get32(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}
fn get64(b: &[u8], i: usize) -> u64 {
    get32(b, i) as u64 | (get32(b, i + 4) as u64) << 32
}

pub(crate) fn crc32(data: &[u8], crc: u32) -> u32 {
    static TABLE: OnceLock<[u32; 256]> = OnceLock::new();
    let t = TABLE.get_or_init(|| {
        let mut t = [0u32; 256];
        for (i, e) in t.iter_mut().enumerate() {
            let mut c = i as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            }
            *e = c;
        }
        t
    });
    let mut c = !crc;
    for &b in data {
        c = t[((c ^ b as u32) & 0xFF) as usize] ^ (c >> 8);
    }
    !c
}

/// What GlassAmp needs from the stream header, read without libancle (for the library view).
#[derive(Clone, Copy, Debug)]
pub struct HeaderInfo {
    pub header_size: usize,
    pub sample_rate: u32,
    #[allow(dead_code)]
    pub channels: u16,
    pub total_samples: u64,
}

impl HeaderInfo {
    pub fn duration_secs(&self) -> f64 {
        if self.sample_rate == 0 {
            0.0
        } else {
            self.total_samples as f64 / self.sample_rate as f64
        }
    }
}

/// Layout: magic "ANCL", u8 version, u16 header_size, u32 sample_rate, u8 channels,
/// u32 channel_mask, u16 frame_size, u16 pre_skip, u64 total_samples, ... , u32 crc32.
pub fn parse_header(b: &[u8]) -> Result<HeaderInfo, String> {
    if b.len() < 30 || &b[..4] != b"ANCL" {
        return Err("Not an ANCLE file".into());
    }
    if b[4] != 1 {
        return Err(format!("ANCLE bitstream version {} isn't supported", b[4]));
    }
    let size = get16(b, 5) as usize;
    if size < 30 || size > b.len() {
        return Err("Truncated ANCLE header".into());
    }
    if crc32(&b[..size - 4], 0) != get32(b, size - 4) {
        return Err("ANCLE header checksum mismatch".into());
    }
    Ok(HeaderInfo {
        header_size: size,
        sample_rate: get32(b, 7),
        channels: b[11] as u16,
        total_samples: get64(b, 20),
    })
}

/// Reads just the header of a file (for the library: duration, rate, channels).
pub fn probe(path: &Path) -> Option<HeaderInfo> {
    use std::io::Read;
    let mut f = std::fs::File::open(path).ok()?;
    let mut b = vec![0u8; 512];
    let n = f.read(&mut b).ok()?;
    b.truncate(n);
    parse_header(&b).ok()
}

struct Page {
    pos: usize,
    first: i64,
    key: bool,
}

/// A whole `.ancl` file in memory (they're small: ~1 MB per minute at 128 kbit/s).
struct Container {
    buf: Vec<u8>,
    hdr: HeaderInfo,
    data_end: usize,
    index: Vec<(i64, usize)>, // keyframe frame index -> page offset
    pos: usize,
    pending: Vec<(usize, usize)>, // (offset, len) of the packets of the current page
    pend_i: usize,
}

impl Container {
    fn open(path: &Path) -> Result<Self, String> {
        let buf = std::fs::read(path).map_err(|e| e.to_string())?;
        let hdr = parse_header(&buf)?;
        let mut data_end = buf.len();
        let mut index = vec![];
        let n = buf.len();
        if n >= hdr.header_size + 12 && &buf[n - 4..] == b"AnEd" {
            let ixo = get64(&buf, n - 12) as usize;
            if ixo + 8 <= n && &buf[ixo..ixo + 4] == b"AnIx" {
                let cnt = get32(&buf, ixo + 4) as usize;
                if ixo + 8 + cnt * 16 + 12 <= n {
                    for i in 0..cnt {
                        let e = ixo + 8 + i * 16;
                        index.push((get64(&buf, e) as i64, get64(&buf, e + 8) as usize));
                    }
                    data_end = ixo;
                }
            }
        }
        let pos = hdr.header_size;
        Ok(Self { buf, hdr, data_end, index, pos, pending: vec![], pend_i: 0 })
    }

    fn page_at(&self, p: usize) -> Option<Page> {
        let b = &self.buf;
        if p + 10 > self.data_end || &b[p..p + 4] != b"AnPg" {
            return None;
        }
        Some(Page { pos: p, first: get32(b, p + 4) as i64, key: b[p + 9] & 1 != 0 })
    }

    /// Reads the next page into `pending`. Damaged pages are skipped (the decoder conceals them
    /// and resumes at the next keyframe).
    fn read_page(&mut self) -> bool {
        while self.pos + 10 <= self.data_end {
            let p = self.pos;
            if &self.buf[p..p + 4] != b"AnPg" {
                self.pos += 1; // resync
                continue;
            }
            let n = self.buf[p + 8] as usize;
            let mut q = p + 10;
            let mut sizes = Vec::with_capacity(n);
            let mut bad = false;
            for _ in 0..n {
                let (mut v, mut sh) = (0usize, 0);
                loop {
                    if q >= self.data_end || sh > 28 {
                        bad = true;
                        break;
                    }
                    let c = self.buf[q];
                    q += 1;
                    v |= ((c & 0x7F) as usize) << sh;
                    sh += 7;
                    if c & 0x80 == 0 {
                        break;
                    }
                }
                if bad {
                    break;
                }
                sizes.push(v);
            }
            let total: usize = sizes.iter().sum();
            if bad || q + 4 + total > self.data_end {
                self.pos += 4;
                continue;
            }
            let crc = get32(&self.buf, q);
            let c2 = crc32(&self.buf[q + 4..q + 4 + total], crc32(&self.buf[p + 4..q], 0));
            let mut d = q + 4;
            self.pending.clear();
            self.pend_i = 0;
            if c2 == crc {
                for s in sizes {
                    self.pending.push((d, s));
                    d += s;
                }
            } else {
                d += total;
            }
            self.pos = d;
            if !self.pending.is_empty() {
                return true;
            }
        }
        false
    }

    fn next(&mut self) -> Option<(usize, usize)> {
        while self.pend_i >= self.pending.len() {
            if !self.read_page() {
                return None;
            }
        }
        let r = self.pending[self.pend_i];
        self.pend_i += 1;
        Some(r)
    }

    /// Positions on the keyframe page at or before `frame`; returns that keyframe's index.
    fn seek_frame(&mut self, frame: i64) -> i64 {
        self.pending.clear();
        self.pend_i = 0;
        if !self.index.is_empty() {
            let i = self.index.partition_point(|e| e.0 <= frame).saturating_sub(1);
            let (f, off) = self.index[i];
            self.pos = off;
            return f;
        }
        let (mut best, mut best_f) = (self.hdr.header_size, 0);
        let mut p = self.hdr.header_size;
        while p + 10 <= self.data_end {
            match self.page_at(p) {
                Some(pg) => {
                    if pg.first > frame {
                        break;
                    }
                    if pg.key {
                        best = pg.pos;
                        best_f = pg.first;
                    }
                    p += 10;
                }
                None => p += 1,
            }
        }
        self.pos = best;
        best_f
    }
}

// ---------------------------------------------------------------- decoder

pub struct AnclDecoder {
    api: &'static Api,
    dec: *mut c_void,
    c: Container,
    pub rate: u32,
    pub channels: u16,
    out: Vec<f32>,
}

// The decoder handle is only ever used from the audio thread that owns this value.
unsafe impl Send for AnclDecoder {}

impl AnclDecoder {
    pub fn open(path: &Path) -> Result<Self, String> {
        let c = Container::open(path)?;
        let api = api()?;
        let mut err = [0 as c_char; 256];
        let hb = &c.buf[..c.hdr.header_size];
        let dec = unsafe { (api.create)(hb.as_ptr(), hb.len(), std::ptr::null(), err.as_mut_ptr(), err.len()) };
        if dec.is_null() {
            let msg = unsafe { std::ffi::CStr::from_ptr(err.as_ptr()) }.to_string_lossy().into_owned();
            return Err(format!("ANCLE: {}", if msg.is_empty() { "cannot create decoder".into() } else { msg }));
        }
        let mut info: StreamInfo = unsafe { std::mem::zeroed() };
        unsafe { (api.info)(dec, &mut info) };
        let channels = (info.channels.max(1)) as u16;
        let rate = if info.sample_rate > 0 { info.sample_rate } else { c.hdr.sample_rate };
        Ok(Self { api, dec, c, rate, channels, out: vec![0.0; FRAME * channels as usize] })
    }

    /// Decodes packets until some audio comes out; appends interleaved samples to `buf`.
    /// false = end of stream.
    pub fn decode_into(&mut self, buf: &mut Vec<f32>) -> bool {
        let ch = self.channels as usize;
        loop {
            let Some((off, len)) = self.c.next() else { return false };
            let pkt = &self.c.buf[off..off + len];
            let mut status = 0;
            let n = unsafe { (self.api.decode)(self.dec, pkt.as_ptr(), pkt.len(), self.out.as_mut_ptr(), 3, &mut status) };
            if n > 0 {
                let n = (n as usize).min(FRAME);
                buf.extend_from_slice(&self.out[..n * ch]);
                return true;
            }
            // n == 0: pre-skip, or skipping to the next keyframe; n < 0: bad packet. Keep going.
        }
    }

    /// Seek so that the next decoded sample is at `secs`.
    pub fn seek(&mut self, secs: f64) {
        let start = (secs.max(0.0) * self.rate as f64).round() as i64;
        // Output sample s comes from frame s/1024 + 1; start at the keyframe before it.
        let target = start / FRAME as i64 + 1;
        let kf = self.c.seek_frame(target - 1);
        let discard = (start - kf * FRAME as i64).max(0);
        unsafe { (self.api.seek_reset)(self.dec, kf, discard) };
    }

}

impl Drop for AnclDecoder {
    fn drop(&mut self) {
        unsafe { (self.api.destroy)(self.dec) };
    }
}

#[cfg(test)]
mod tests {
    //! Needs libancle and a test file: `ANCLE_TEST_DIR=dir cargo test ancle`, where `dir` holds
    //! `t.ancl`, `ref.wav` (`ancle decode t.ancl ref.wav --bits 32`) and `ref_seek.wav`
    //! (`... --start 5.3 --duration 2`). Skipped when ANCLE_TEST_DIR isn't set.
    use super::*;

    fn wav32(p: &Path) -> Vec<f32> {
        let b = std::fs::read(p).unwrap();
        let mut i = 12;
        let mut fmt = 0;
        while i + 8 <= b.len() {
            let id = &b[i..i + 4];
            let n = get32(&b, i + 4) as usize;
            if id == b"fmt " {
                fmt = get16(&b, i + 8);
            }
            if id == b"data" {
                let d = &b[i + 8..(i + 8 + n).min(b.len())];
                return d
                    .chunks_exact(4)
                    .map(|c| {
                        let v = [c[0], c[1], c[2], c[3]];
                        if fmt == 3 { f32::from_le_bytes(v) } else { i32::from_le_bytes(v) as f32 / 2147483648.0 }
                    })
                    .collect();
            }
            i += 8 + n + (n & 1);
        }
        panic!("no data chunk")
    }

    fn decode_from(d: &mut AnclDecoder, want: usize) -> Vec<f32> {
        let mut v = vec![];
        while v.len() < want && d.decode_into(&mut v) {}
        v.truncate(want);
        v
    }

    fn max_diff(a: &[f32], b: &[f32]) -> f32 {
        a.iter().zip(b).map(|(x, y)| (x - y).abs()).fold(0.0, f32::max)
    }

    #[test]
    fn ancle_matches_reference_decoder() {
        let Some(dir) = std::env::var_os("ANCLE_TEST_DIR").map(PathBuf::from) else { return };
        let h = probe(&dir.join("t.ancl")).unwrap();
        assert!(h.duration_secs() > 1.0);

        let r = wav32(&dir.join("ref.wav"));
        let mut d = AnclDecoder::open(&dir.join("t.ancl")).unwrap();
        let ours = decode_from(&mut d, usize::MAX);
        assert_eq!(ours.len(), r.len(), "length");
        let m = max_diff(&ours, &r);
        assert!(m < 1e-6, "full decode differs by {m}");

        let rs = wav32(&dir.join("ref_seek.wav"));
        d.seek(5.3);
        let ours = decode_from(&mut d, rs.len());
        let m = max_diff(&ours, &rs);
        assert!(m < 1e-6, "seek decode differs by {m}");
        // seek backwards too
        d.seek(0.0);
        let ours = decode_from(&mut d, 4096);
        assert!(max_diff(&ours, &r[..4096]) < 1e-6, "seek to 0");
    }
}
