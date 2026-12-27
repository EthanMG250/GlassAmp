//! Discord Rich Presence over the local IPC pipe (no extra crate needed).
//! Activity type 2 = "Listening to <name>".
use crate::spotify::SpMsg;
use serde_json::{json, Value};
use std::{
    io::{Read, Write},
    sync::mpsc::{self, RecvTimeoutError, Sender},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// Put the Application ID of your own Discord application here before publishing a release and
/// users get rich presence with zero setup (they can still override it in Settings).
pub const DEFAULT_APP_ID: &str = "1583434844057239555";

/// Art-asset key you upload to your Discord application (assets/logo.png).
pub const LOGO_KEY: &str = "glassamp_logo";

pub struct Info {
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub cover: Option<String>,
    pub pos: f64,
    pub dur: f64,
    pub playing: bool,
}

pub fn unix_now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn pad(s: &str) -> String {
    let mut s: String = s.chars().take(120).collect();
    if s.chars().count() < 2 {
        s.push('\u{00A0}'); // Discord rejects 1-character fields
    }
    s
}

/// `brand` is "GlassAmp" (liquid glass on) or "Amp" (off). `info == None` = idle.
pub fn activity(brand: &str, info: Option<&Info>, timestamps: bool) -> Value {
    match info {
        None => json!({
            "type": 2, "name": brand, "status_display_type": 0,
            "details": "Idle", "state": "Browsing the library",
            "assets": { "large_image": LOGO_KEY, "large_text": brand }
        }),
        Some(i) => {
            let mut a = json!({
                "type": 2,
                "name": pad(&i.title),
                "status_display_type": 0,
                "details": pad(&i.title),
            });
            if let Some(ar) = &i.artist {
                a["state"] = json!(pad(ar));
            }
            let large_text = i.album.clone().unwrap_or_else(|| i.title.clone());
            a["assets"] = json!({
                "large_image": i.cover.clone().unwrap_or_else(|| LOGO_KEY.to_string()),
                "large_text": pad(&large_text),
                "small_image": LOGO_KEY,
                "small_text": if i.playing { brand.to_string() } else { format!("{brand} · paused") },
            });
            if timestamps && i.playing {
                let start = unix_now() - i.pos as i64;
                a["timestamps"] = if i.dur > 0.0 {
                    json!({ "start": start, "end": start + i.dur as i64 })
                } else {
                    json!({ "start": start })
                };
            }
            a
        }
    }
}

/// Cover art for Discord must be a public URL. Looked up on the iTunes Search API
/// (artist + title); falls back to the GlassAmp logo when nothing is found.
pub fn lookup_cover(track: u64, artist: String, title: String, tx: Sender<SpMsg>) {
    thread::spawn(move || {
        let term = format!("{artist} {title}");
        let url = ureq::get("https://itunes.apple.com/search")
            .query("term", &term)
            .query("entity", "song")
            .query("limit", "1")
            .call()
            .ok()
            .and_then(|r| r.into_json::<Value>().ok())
            .and_then(|v| v["results"][0]["artworkUrl100"].as_str().map(|s| s.replace("100x100bb", "600x600bb")));
        let _ = tx.send(SpMsg::DiscordCover(track, url));
    });
}

// -------------------------------------------------------------- IPC plumbing
trait Stream: Read + Write + Send {}
impl<T: Read + Write + Send> Stream for T {}

fn open_pipe() -> Option<Box<dyn Stream>> {
    for i in 0..10 {
        #[cfg(windows)]
        {
            if let Ok(f) = std::fs::OpenOptions::new().read(true).write(true).open(format!(r"\\?\pipe\discord-ipc-{i}")) {
                return Some(Box::new(f));
            }
        }
        #[cfg(unix)]
        {
            let mut bases: Vec<String> = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"]
                .iter()
                .filter_map(|k| std::env::var(k).ok())
                .collect();
            bases.push("/tmp".into());
            if let Ok(x) = std::env::var("XDG_RUNTIME_DIR") {
                bases.push(format!("{x}/app/com.discordapp.Discord"));
                bases.push(format!("{x}/snap.discord"));
            }
            for b in bases {
                if let Ok(s) = std::os::unix::net::UnixStream::connect(format!("{b}/discord-ipc-{i}")) {
                    return Some(Box::new(s));
                }
            }
        }
    }
    None
}

fn write_frame(s: &mut dyn Stream, op: u32, v: &Value) -> std::io::Result<()> {
    let body = v.to_string();
    let mut buf = Vec::with_capacity(8 + body.len());
    buf.extend_from_slice(&op.to_le_bytes());
    buf.extend_from_slice(&(body.len() as u32).to_le_bytes());
    buf.extend_from_slice(body.as_bytes());
    s.write_all(&buf)?;
    s.flush()
}
fn read_frame(s: &mut dyn Stream) -> std::io::Result<(u32, Value)> {
    let mut h = [0u8; 8];
    s.read_exact(&mut h)?;
    let op = u32::from_le_bytes([h[0], h[1], h[2], h[3]]);
    let len = u32::from_le_bytes([h[4], h[5], h[6], h[7]]) as usize;
    if len > 1 << 20 {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "frame too large"));
    }
    let mut b = vec![0u8; len];
    s.read_exact(&mut b)?;
    Ok((op, serde_json::from_slice(&b).unwrap_or(Value::Null)))
}

fn connect(client_id: &str) -> Option<Box<dyn Stream>> {
    let mut s = open_pipe()?;
    write_frame(&mut *s, 0, &json!({ "v": 1, "client_id": client_id })).ok()?;
    let (_, v) = read_frame(&mut *s).ok()?;
    if v["evt"] == "READY" {
        Some(s)
    } else {
        None
    }
}

fn send_activity(s: &mut dyn Stream, activity: &Value, nonce: u64) -> std::io::Result<()> {
    let payload = json!({
        "cmd": "SET_ACTIVITY",
        "args": { "pid": std::process::id(), "activity": activity },
        "nonce": nonce.to_string(),
    });
    write_frame(s, 1, &payload)?;
    read_frame(s)?;
    Ok(())
}

enum Cmd {
    Set(Value),
    Clear,
    Quit,
}

pub struct Presence {
    tx: Sender<Cmd>,
}
impl Presence {
    pub fn new(client_id: String) -> Self {
        let (tx, rx) = mpsc::channel::<Cmd>();
        thread::spawn(move || {
            let mut conn: Option<Box<dyn Stream>> = None;
            let mut desired: Option<Value> = None; // Some(Null) = clear
            let mut dirty = false;
            let mut last_try = Instant::now().checked_sub(Duration::from_secs(60)).unwrap_or_else(Instant::now);
            let mut nonce = 0u64;
            loop {
                match rx.recv_timeout(Duration::from_secs(2)) {
                    Ok(Cmd::Set(v)) => {
                        desired = Some(v);
                        dirty = true;
                    }
                    Ok(Cmd::Clear) => {
                        desired = Some(Value::Null);
                        dirty = true;
                    }
                    Ok(Cmd::Quit) | Err(RecvTimeoutError::Disconnected) => {
                        if let Some(c) = conn.as_mut() {
                            nonce += 1;
                            let _ = send_activity(&mut **c, &Value::Null, nonce);
                        }
                        break;
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                }
                if dirty {
                    if conn.is_none() && last_try.elapsed() >= Duration::from_secs(5) {
                        last_try = Instant::now();
                        conn = connect(&client_id);
                    }
                    if let (Some(c), Some(a)) = (conn.as_mut(), desired.as_ref()) {
                        nonce += 1;
                        if send_activity(&mut **c, a, nonce).is_ok() {
                            dirty = false;
                        } else {
                            conn = None;
                        }
                    }
                }
            }
        });
        Self { tx }
    }
    pub fn set(&self, v: Value) {
        let _ = self.tx.send(Cmd::Set(v));
    }
    pub fn clear(&self) {
        let _ = self.tx.send(Cmd::Clear);
    }
}
impl Drop for Presence {
    fn drop(&mut self) {
        let _ = self.tx.send(Cmd::Quit);
    }
}
