//! Tags and cover art inside .ancl and .anne files (the VMF1 project's shared tag chunk).
//!
//! Layout, after the seek index and before the 12-byte trailer:
//! `[tag "AnMd" (.ancl) or "ANMD" (.anne)] [u32 size] [u32 crc32(payload)] [payload]`
//! with `payload = u8 version (1), u32 count, item * count`, where an item is
//! kind 1 (text: u16 key_len, key, u32 value_len, value) or
//! kind 2 (picture: u8 type, u16 mime_len, mime, u16 desc_len, desc, u32 data_len, data).
//! The trailer is `u64 index offset` + the end tag, and the index is `tag, u32 n, n * 16 bytes`.
//! Writing only rewrites the bytes between the index and the trailer, so the audio is never touched.
use crate::ancle::crc32;
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

#[derive(Clone, Debug, Default)]
pub struct Picture {
    pub kind: u8,
    pub mime: String,
    pub description: String,
    pub data: Vec<u8>,
}

#[derive(Clone, Debug, Default)]
pub struct Tags {
    /// keys are lower case
    pub text: Vec<(String, String)>,
    pub pictures: Vec<Picture>,
}

impl Tags {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.text.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str()).filter(|v| !v.trim().is_empty())
    }
    pub fn set(&mut self, key: &str, value: &str) {
        let key = key.to_ascii_lowercase();
        self.text.retain(|(k, _)| *k != key);
        if !value.trim().is_empty() {
            self.text.push((key, value.trim().to_string()));
        }
    }
    /// The front cover (type 3), else the first picture.
    pub fn cover(&self) -> Option<&[u8]> {
        self.pictures.iter().find(|p| p.kind == 3).or_else(|| self.pictures.first()).map(|p| p.data.as_slice())
    }

    fn payload(&self) -> Vec<u8> {
        let mut b = vec![1u8];
        b.extend_from_slice(&((self.text.len() + self.pictures.len()) as u32).to_le_bytes());
        for (k, v) in &self.text {
            let k = &k.as_bytes()[..k.len().min(65535)];
            b.push(1);
            b.extend_from_slice(&(k.len() as u16).to_le_bytes());
            b.extend_from_slice(k);
            b.extend_from_slice(&(v.len() as u32).to_le_bytes());
            b.extend_from_slice(v.as_bytes());
        }
        for p in &self.pictures {
            let m = &p.mime.as_bytes()[..p.mime.len().min(65535)];
            let d = &p.description.as_bytes()[..p.description.len().min(65535)];
            b.push(2);
            b.push(p.kind);
            b.extend_from_slice(&(m.len() as u16).to_le_bytes());
            b.extend_from_slice(m);
            b.extend_from_slice(&(d.len() as u16).to_le_bytes());
            b.extend_from_slice(d);
            b.extend_from_slice(&(p.data.len() as u32).to_le_bytes());
            b.extend_from_slice(&p.data);
        }
        b
    }

    fn parse(p: &[u8]) -> Option<Tags> {
        let mut i = 0usize;
        let take = |i: &mut usize, n: usize| -> Option<&[u8]> {
            let s = p.get(*i..*i + n)?;
            *i += n;
            Some(s)
        };
        let u16_ = |i: &mut usize| take(i, 2).map(|s| u16::from_le_bytes([s[0], s[1]]) as usize);
        let u32_ = |i: &mut usize| take(i, 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]) as usize);
        if *p.first()? != 1 {
            return None;
        }
        i += 1;
        let count = u32_(&mut i)?;
        let mut t = Tags::default();
        for _ in 0..count {
            match *take(&mut i, 1)?.first()? {
                1 => {
                    let kl = u16_(&mut i)?;
                    let k = String::from_utf8_lossy(take(&mut i, kl)?).to_ascii_lowercase();
                    let vl = u32_(&mut i)?;
                    let v = String::from_utf8_lossy(take(&mut i, vl)?).into_owned();
                    t.text.push((k, v));
                }
                2 => {
                    let kind = *take(&mut i, 1)?.first()?;
                    let ml = u16_(&mut i)?;
                    let mime = String::from_utf8_lossy(take(&mut i, ml)?).into_owned();
                    let dl = u16_(&mut i)?;
                    let description = String::from_utf8_lossy(take(&mut i, dl)?).into_owned();
                    let sz = u32_(&mut i)?;
                    let data = take(&mut i, sz)?.to_vec();
                    t.pictures.push(Picture { kind, mime, description, data });
                }
                _ => break, // an unknown kind has no known length: keep what was read
            }
        }
        Some(t)
    }
}

/// The three tags of a format: index, trailer end, metadata chunk.
fn tags_for(path: &Path) -> Option<(&'static [u8; 4], &'static [u8; 4], &'static [u8; 4])> {
    match crate::model::ext(path).as_str() {
        "ancl" => Some((b"AnIx", b"AnEd", b"AnMd")),
        "anne" => Some((b"ANIX", b"ANED", b"ANMD")),
        _ => None,
    }
}

/// Where the metadata area starts (right after the index) and where the trailer starts.
fn layout(f: &mut File, ix: &[u8; 4], end: &[u8; 4]) -> Option<(u64, u64)> {
    let size = f.seek(SeekFrom::End(0)).ok()?;
    if size < 20 {
        return None;
    }
    let mut t = [0u8; 12];
    f.seek(SeekFrom::Start(size - 12)).ok()?;
    f.read_exact(&mut t).ok()?;
    if &t[8..12] != end {
        return None;
    }
    let ixo = u64::from_le_bytes(t[..8].try_into().ok()?);
    if ixo + 8 > size - 12 {
        return None;
    }
    let mut h = [0u8; 8];
    f.seek(SeekFrom::Start(ixo)).ok()?;
    f.read_exact(&mut h).ok()?;
    if &h[..4] != ix {
        return None;
    }
    let n = u32::from_le_bytes([h[4], h[5], h[6], h[7]]) as u64;
    let mpos = ixo + 8 + n * 16;
    (mpos <= size - 12).then_some((mpos, size - 12))
}

/// Reads the tags without touching the audio. `None` when the file has no (intact) tag chunk.
pub fn read(path: &Path) -> Option<Tags> {
    let (ix, end, md) = tags_for(path)?;
    let mut f = File::open(path).ok()?;
    let (mpos, tpos) = layout(&mut f, ix, end)?;
    let len = (tpos - mpos) as usize;
    if len < 12 || len > (1 << 30) {
        return None;
    }
    let mut buf = vec![0u8; len];
    f.seek(SeekFrom::Start(mpos)).ok()?;
    f.read_exact(&mut buf).ok()?;
    if &buf[..4] != md {
        return None;
    }
    let sz = u32::from_le_bytes(buf[4..8].try_into().ok()?) as usize;
    let crc = u32::from_le_bytes(buf[8..12].try_into().ok()?);
    let pl = buf.get(12..12 + sz)?;
    if crc32(pl, 0) != crc {
        return None;
    }
    Tags::parse(pl)
}

/// Replaces the tag chunk (keeping the trailer), so the audio and every index offset stay put.
pub fn write(path: &Path, tags: &Tags) -> Result<(), String> {
    let (ix, end, md) = tags_for(path).ok_or("not an .ancl or .anne file")?;
    let mut f = OpenOptions::new().read(true).write(true).open(path).map_err(|e| e.to_string())?;
    let (mpos, tpos) = layout(&mut f, ix, end).ok_or("the file's index or trailer is damaged")?;
    let mut trailer = [0u8; 12];
    f.seek(SeekFrom::Start(tpos)).map_err(|e| e.to_string())?;
    f.read_exact(&mut trailer).map_err(|e| e.to_string())?;
    let mut out = vec![];
    if !tags.text.is_empty() || !tags.pictures.is_empty() {
        let pl = tags.payload();
        out.extend_from_slice(md);
        out.extend_from_slice(&(pl.len() as u32).to_le_bytes());
        out.extend_from_slice(&crc32(&pl, 0).to_le_bytes());
        out.extend_from_slice(&pl);
    }
    out.extend_from_slice(&trailer);
    f.seek(SeekFrom::Start(mpos)).map_err(|e| e.to_string())?;
    f.write_all(&out).map_err(|e| e.to_string())?;
    f.set_len(mpos + out.len() as u64).map_err(|e| e.to_string())?;
    f.sync_all().map_err(|e| e.to_string())
}

/// "3" or "3/12" -> 3
pub fn number(v: &str) -> Option<u32> {
    v.split('/').next()?.trim().parse().ok()
}
/// "2010-09-08" or "2010" -> 2010
pub fn year(v: &str) -> Option<u32> {
    v.get(..4)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes tags into copies of the test .ancl and .anne, reads them back, then removes them again
    /// and checks the file is byte-for-byte what it was. Set ANCLE_TEST_DIR to a folder with t.ancl and t.anne.
    #[test]
    fn tags_round_trip() {
        let Ok(dir) = std::env::var("ANCLE_TEST_DIR") else { return };
        for name in ["t.ancl", "t.anne"] {
            let src = Path::new(&dir).join(name);
            let Ok(orig) = std::fs::read(&src) else { continue };
            let tmp = std::env::temp_dir().join(format!("avtags-{}-{name}", std::process::id()));
            std::fs::write(&tmp, &orig).unwrap();
            let mut t = read(&tmp).unwrap_or_default();
            t.set("title", "Waiting for the End");
            t.set("artist", "Linkin Park");
            t.set("track", "8/15");
            t.pictures.push(Picture { kind: 3, mime: "image/png".into(), description: String::new(), data: vec![1, 2, 3] });
            write(&tmp, &t).unwrap();
            let back = read(&tmp).expect("tags read back");
            assert_eq!(back.get("title"), Some("Waiting for the End"));
            assert_eq!(back.get("artist"), Some("Linkin Park"));
            assert_eq!(back.get("track").and_then(number), Some(8));
            assert_eq!(back.cover(), Some(&[1u8, 2, 3][..]));
            write(&tmp, &Tags::default()).unwrap();
            assert!(read(&tmp).is_none());
            assert_eq!(std::fs::read(&tmp).unwrap(), orig, "{name} changed after removing the tags");
            let _ = std::fs::remove_file(&tmp);
        }
    }
}
