//! ANLE (`.anne`, lossless / nearly lossless) playback.
//!
//! ANLE has no shared library yet, so GlassAmp plays `.anne` files through the `anle` command-line
//! decoder: `anle decode FILE - --start SEC` writes a WAV stream to a pipe, which is read here.
//! Seeking restarts the decoder at the new position (every 8192-frame block is a seek point, so
//! that's instant). GlassAmp builds and runs without `anle`; `.anne` files then report
//! "anle not found". Where it is looked for, in order:
//!
//! * `$ANLE_BIN` (full path to the `anle` program),
//! * `anle` on `$PATH`,
//! * next to the GlassAmp executable, `~/.local/bin`, `/usr/local/bin`, `/usr/bin`.
//!
//! Format reference: `docs/ANLE.md` in the VMF1/ANCLE repository.
use std::{
    io::{BufReader, Read},
    path::{Path, PathBuf},
    process::{Child, ChildStdout, Command, Stdio},
    sync::OnceLock,
};

fn exe_name() -> &'static str {
    if cfg!(windows) {
        "anle.exe"
    } else {
        "anle"
    }
}

fn find_bin() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("ANLE_BIN").map(PathBuf::from) {
        if p.is_file() {
            return Some(p);
        }
    }
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    if let Some(d) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        dirs.push(d);
    }
    if let Some(h) = dirs::home_dir() {
        dirs.push(h.join(".local/bin"));
    }
    dirs.push("/usr/local/bin".into());
    dirs.push("/usr/bin".into());
    dirs.into_iter().map(|d| d.join(exe_name())).find(|p| p.is_file())
}

fn bin() -> Result<&'static PathBuf, String> {
    static BIN: OnceLock<Option<PathBuf>> = OnceLock::new();
    BIN.get_or_init(find_bin)
        .as_ref()
        .ok_or_else(|| "anle not found. Install the anle tool, or set ANLE_BIN to its path".to_string())
}

/// Where the `anle` decoder is, or why it couldn't be found (shown in Settings).
pub fn status() -> Result<String, String> {
    bin().map(|p| p.display().to_string())
}

// ---------------------------------------------------------------- .anne header

fn get16(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}
fn get32(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}
fn get64(b: &[u8], i: usize) -> u64 {
    get32(b, i) as u64 | (get32(b, i + 4) as u64) << 32
}

#[derive(Clone, Copy, Debug)]
pub struct HeaderInfo {
    pub sample_rate: u32,
    pub channels: u16,
    #[allow(dead_code)]
    pub bits: u8,
    pub total_frames: u64,
}

impl HeaderInfo {
    pub fn duration_secs(&self) -> f64 {
        if self.sample_rate == 0 {
            0.0
        } else {
            self.total_frames as f64 / self.sample_rate as f64
        }
    }
}

/// Layout: "ANLE", u8 version, u16 header_size, u32 sample_rate, u8 channels, u8 bits,
/// u32 channel_mask, u64 total_frames, ..., u32 crc32 of the bytes before it.
pub fn parse_header(b: &[u8]) -> Result<HeaderInfo, String> {
    if b.len() < 25 || &b[..4] != b"ANLE" {
        return Err("Not an ANLE file".into());
    }
    if b[4] != 1 {
        return Err(format!("ANLE version {} isn't supported", b[4]));
    }
    let size = get16(b, 5) as usize;
    if size < 25 || size > b.len() {
        return Err("Truncated ANLE header".into());
    }
    if crate::ancle::crc32(&b[..size - 4], 0) != get32(b, size - 4) {
        return Err("ANLE header checksum mismatch".into());
    }
    let h = HeaderInfo { sample_rate: get32(b, 7), channels: b[11] as u16, bits: b[12], total_frames: get64(b, 17) };
    if h.sample_rate == 0 || h.channels == 0 || h.channels > 8 {
        return Err("Bad ANLE header".into());
    }
    Ok(h)
}

pub fn probe(path: &Path) -> Option<HeaderInfo> {
    let mut f = std::fs::File::open(path).ok()?;
    let mut b = vec![0u8; 256];
    let n = f.read(&mut b).ok()?;
    b.truncate(n);
    parse_header(&b).ok()
}

// ---------------------------------------------------------------- decoder (piped `anle decode`)

struct Pipe {
    child: Child,
    out: BufReader<ChildStdout>,
    bytes_per_sample: usize,
}

impl Pipe {
    fn start(path: &Path, start_secs: f64) -> Result<Pipe, String> {
        let mut cmd = Command::new(bin()?);
        cmd.arg("decode").arg(path).arg("-");
        if start_secs > 0.0 {
            cmd.arg("--start").arg(format!("{start_secs:.6}"));
        }
        let mut child = cmd
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("anle: {e}"))?;
        let out = child.stdout.take().ok_or("anle: no output pipe")?;
        let mut p = Pipe { child, out: BufReader::with_capacity(1 << 16, out), bytes_per_sample: 2 };
        p.read_wav_header()?;
        Ok(p)
    }

    fn read_exact(&mut self, n: usize) -> Result<Vec<u8>, String> {
        let mut b = vec![0u8; n];
        self.out.read_exact(&mut b).map_err(|_| "anle: the decoder stopped (damaged file?)".to_string())?;
        Ok(b)
    }

    /// Reads RIFF/WAVE up to the start of the data chunk (the size fields are not trusted: a
    /// stream may be written before its length is known).
    fn read_wav_header(&mut self) -> Result<(), String> {
        let riff = self.read_exact(12)?;
        if &riff[..4] != b"RIFF" || &riff[8..] != b"WAVE" {
            return Err("anle: unexpected output".into());
        }
        loop {
            let ch = self.read_exact(8)?;
            let n = get32(&ch, 4) as usize;
            match &ch[..4] {
                b"fmt " => {
                    let f = self.read_exact(n + (n & 1))?;
                    let bits = get16(&f, 14) as usize;
                    if !matches!(bits, 8 | 16 | 24 | 32) {
                        return Err(format!("anle: {bits}-bit output isn't supported"));
                    }
                    self.bytes_per_sample = bits / 8;
                }
                b"data" => return Ok(()),
                _ => {
                    self.read_exact(n + (n & 1))?;
                }
            }
        }
    }
}

impl Drop for Pipe {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub struct AnneDecoder {
    path: PathBuf,
    pipe: Option<Pipe>,
    pub rate: u32,
    pub channels: u16,
    raw: Vec<u8>,
}

impl AnneDecoder {
    pub fn open(path: &Path) -> Result<Self, String> {
        let h = probe(path).ok_or_else(|| "Not a valid ANLE (.anne) file".to_string())?;
        let pipe = Pipe::start(path, 0.0)?;
        Ok(Self { path: path.to_path_buf(), pipe: Some(pipe), rate: h.sample_rate, channels: h.channels, raw: vec![] })
    }

    /// Appends up to 4096 frames of interleaved samples to `buf`. false = end of stream.
    pub fn decode_into(&mut self, buf: &mut Vec<f32>) -> bool {
        let Some(p) = self.pipe.as_mut() else { return false };
        let bps = p.bytes_per_sample;
        let frame = bps * self.channels as usize;
        self.raw.resize(4096 * frame, 0);
        // Read whole frames only.
        let mut got = 0;
        while got < frame || got % frame != 0 {
            match p.out.read(&mut self.raw[got..]) {
                Ok(0) | Err(_) => break,
                Ok(n) => got += n,
            }
            if got >= self.raw.len() {
                break;
            }
        }
        let got = got - got % frame;
        if got == 0 {
            self.pipe = None;
            return false;
        }
        let s = &self.raw[..got];
        match bps {
            1 => buf.extend(s.iter().map(|&b| (b as f32 - 128.0) / 128.0)),
            2 => buf.extend(s.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0)),
            3 => buf.extend(s.chunks_exact(3).map(|c| (i32::from_le_bytes([0, c[0], c[1], c[2]]) >> 8) as f32 / 8_388_608.0)),
            _ => buf.extend(s.chunks_exact(4).map(|c| i32::from_le_bytes([c[0], c[1], c[2], c[3]]) as f32 / 2_147_483_648.0)),
        }
        true
    }

    /// Restarts the decoder at `secs`.
    pub fn seek(&mut self, secs: f64) {
        self.pipe = None;
        self.pipe = Pipe::start(&self.path, secs.max(0.0)).ok();
    }
}

#[cfg(test)]
mod tests {
    //! Needs the `anle` tool (ANLE_BIN) and ANCLE_TEST_DIR holding `t.anne`, `ref_anne.wav`
    //! (`anle decode t.anne ref_anne.wav`) and `ref_anne_seek.wav`
    //! (`anle decode t.anne - --start 5.3 --duration 2`). Skipped when ANCLE_TEST_DIR isn't set.
    use super::*;

    fn wav16(p: &Path) -> Vec<f32> {
        let b = std::fs::read(p).unwrap();
        let mut i = 12;
        while i + 8 <= b.len() {
            let n = get32(&b, i + 4) as usize;
            if &b[i..i + 4] == b"data" {
                let end = (i + 8 + n).min(b.len());
                return b[i + 8..end].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0).collect();
            }
            i += 8 + n + (n & 1);
        }
        panic!("no data chunk")
    }

    fn read(d: &mut AnneDecoder, want: usize) -> Vec<f32> {
        let mut v = vec![];
        while v.len() < want && d.decode_into(&mut v) {}
        v.truncate(want);
        v
    }

    #[test]
    fn anne_matches_reference_decoder() {
        let Some(dir) = std::env::var_os("ANCLE_TEST_DIR").map(PathBuf::from) else { return };
        let h = probe(&dir.join("t.anne")).unwrap();
        assert_eq!(h.bits, 16);
        assert!(h.duration_secs() > 1.0);
        let r = wav16(&dir.join("ref_anne.wav"));
        let mut d = AnneDecoder::open(&dir.join("t.anne")).unwrap();
        let ours = read(&mut d, usize::MAX);
        assert_eq!(ours, r, "full decode");
        let rs = wav16(&dir.join("ref_anne_seek.wav"));
        d.seek(5.3);
        assert_eq!(read(&mut d, rs.len()), rs, "seek decode");
        d.seek(0.0);
        assert_eq!(read(&mut d, 4096), r[..4096].to_vec(), "seek to 0");
    }
}
