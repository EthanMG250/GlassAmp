//! Cider (Apple Music client, "Cider 2" codebase, v4.1+): now-playing, remote control, queue and
//! "play this link" over Cider's local RPC API (http://localhost:10767/api/v1/playback/*,
//! `apptoken` header). Playback itself stays inside Cider.
use crate::spotify::SpMsg;
use serde_json::{json, Value};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering::Relaxed},
        mpsc::Sender,
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Conn {
    /// nothing answers on the port (Cider closed, or its RPC server is switched off)
    #[default]
    Off,
    /// Cider answers but wants an API token (Settings -> Connectivity in Cider)
    NoAuth,
    Ready,
    Error(u16),
}

#[derive(Clone)]
pub struct CiderNow {
    pub title: String,
    pub artists: String,
    pub album: String,
    pub cover_url: Option<String>,
    pub duration_ms: i64,
    pub progress_ms: i64,
    pub playing: bool,
    pub at: Instant,
}
impl CiderNow {
    pub fn pos_ms(&self) -> f64 {
        let mut p = self.progress_ms as f64;
        if self.playing {
            p += self.at.elapsed().as_millis() as f64;
        }
        p.min(self.duration_ms.max(0) as f64)
    }
}

#[derive(Clone)]
pub struct QueueItem {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub artist: String,
    pub current: bool,
}

#[derive(Clone)]
pub struct Settings {
    pub port: u16,
    pub token: String,
}
impl Default for Settings {
    fn default() -> Self {
        Self { port: 10767, token: String::new() }
    }
}

#[derive(Default)]
pub struct CiderUi {
    pub conn: Conn,
    pub now: Option<CiderNow>,
    pub cover_url: Option<String>,
    pub queue: Vec<QueueItem>,
    pub active: Arc<AtomicBool>,
    pub queue_wanted: Arc<AtomicBool>,
    pub settings: Arc<Mutex<Settings>>,
    pub port_text: String,
    pub link: String,
    pub status: String,
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout_connect(Duration::from_millis(700)).timeout(Duration::from_secs(3)).build()
}
fn url(s: &Settings, path: &str) -> String {
    format!("http://localhost:{}/api/v1/playback{}", s.port, path)
}
fn get(a: &ureq::Agent, s: &Settings, path: &str) -> Result<ureq::Response, ureq::Error> {
    let mut r = a.get(&url(s, path));
    if !s.token.is_empty() {
        r = r.set("apptoken", &s.token);
    }
    r.call()
}
fn post(a: &ureq::Agent, s: &Settings, path: &str, body: Option<Value>) -> Result<ureq::Response, ureq::Error> {
    let mut r = a.post(&url(s, path));
    if !s.token.is_empty() {
        r = r.set("apptoken", &s.token);
    }
    match body {
        Some(b) => r.send_json(b),
        None => r.call(),
    }
}

fn probe(a: &ureq::Agent, s: &Settings) -> Conn {
    match get(a, s, "/active") {
        Ok(_) => Conn::Ready,
        Err(ureq::Error::Status(c, _)) if c == 401 || c == 403 => Conn::NoAuth,
        Err(ureq::Error::Status(c, _)) => Conn::Error(c),
        Err(_) => Conn::Off,
    }
}

fn fetch_now(a: &ureq::Agent, s: &Settings) -> Option<CiderNow> {
    let v: Value = get(a, s, "/now-playing").ok()?.into_json().ok()?;
    let i = v.get("info")?;
    if i.is_null() {
        return None;
    }
    let playing = get(a, s, "/is-playing")
        .ok()
        .and_then(|r| r.into_json::<Value>().ok())
        .and_then(|v| v["is_playing"].as_bool())
        .unwrap_or(false);
    Some(CiderNow {
        title: i["name"].as_str().unwrap_or("").to_string(),
        artists: i["artistName"].as_str().unwrap_or("").to_string(),
        album: i["albumName"].as_str().unwrap_or("").to_string(),
        cover_url: i["artwork"]["url"].as_str().map(|u| u.replace("{w}", "600").replace("{h}", "600")),
        duration_ms: i["durationInMillis"].as_i64().unwrap_or(0),
        progress_ms: (i["currentPlaybackTime"].as_f64().unwrap_or(0.0) * 1000.0) as i64,
        playing,
        at: Instant::now(),
    })
}

fn fetch_queue(a: &ureq::Agent, s: &Settings) -> Vec<QueueItem> {
    let Some(Ok(v)) = get(a, s, "/queue").ok().map(|r| r.into_json::<Value>()) else { return vec![] };
    let Some(arr) = v.as_array() else { return vec![] };
    arr.iter()
        .take(300)
        .filter_map(|it| {
            let at = it.get("attributes")?;
            let id = it["id"].as_str().map(|s| s.to_string()).or_else(|| it["id"].as_i64().map(|n| n.to_string()))?;
            Some(QueueItem {
                id,
                kind: it["type"].as_str().unwrap_or("song").to_string(),
                name: at["name"].as_str().unwrap_or("").to_string(),
                artist: at["artistName"].as_str().unwrap_or("").to_string(),
                current: it["_state"]["current"].as_i64() == Some(2),
            })
        })
        .collect()
}

/// Background watcher: probes the RPC server once a second (is Cider there? token ok?) and, while
/// Cider mode is active, polls now-playing; while the Cider page is open, the queue.
pub fn start(tx: Sender<SpMsg>, active: Arc<AtomicBool>, queue_wanted: Arc<AtomicBool>, settings: Arc<Mutex<Settings>>) {
    thread::spawn(move || {
        let agent = agent();
        let mut last = Conn::Off;
        let mut first = true;
        let mut last_queue = Instant::now().checked_sub(Duration::from_secs(10)).unwrap_or_else(Instant::now);
        loop {
            thread::sleep(Duration::from_millis(1000));
            let s = settings.lock().unwrap_or_else(|e| e.into_inner()).clone();
            let conn = probe(&agent, &s);
            if first || conn != last {
                first = false;
                last = conn;
                if tx.send(SpMsg::CiderConn(conn)).is_err() {
                    break;
                }
            }
            if conn == Conn::Ready {
                if active.load(Relaxed) && tx.send(SpMsg::CiderNow(fetch_now(&agent, &s))).is_err() {
                    break;
                }
                if queue_wanted.load(Relaxed) && last_queue.elapsed() > Duration::from_secs(4) {
                    last_queue = Instant::now();
                    if tx.send(SpMsg::CiderQueue(fetch_queue(&agent, &s))).is_err() {
                        break;
                    }
                }
            }
        }
    });
}

/// Fire-and-forget POST (play, pause, next, seek, volume, play-url, ...). Errors show up as a toast.
pub fn call(tx: &Sender<SpMsg>, settings: &Arc<Mutex<Settings>>, path: String, body: Option<Value>) {
    let tx = tx.clone();
    let s = settings.lock().unwrap_or_else(|e| e.into_inner()).clone();
    thread::spawn(move || {
        let a = agent();
        match post(&a, &s, &path, body) {
            Ok(_) => {}
            Err(ureq::Error::Status(c, _)) => {
                let _ = tx.send(SpMsg::CiderStatus(format!("Cider answered HTTP {c} for {path}")));
            }
            Err(_) => {
                let _ = tx.send(SpMsg::CiderStatus("Cider isn't reachable".into()));
            }
        }
    });
}

pub fn play_item_body(id: &str, kind: &str) -> Value {
    // queue items say "song"; the RPC wants Apple Music API collection names ("songs", "music-videos", ...)
    let t = match kind {
        "song" => "songs".to_string(),
        "musicVideo" | "music-video" => "music-videos".to_string(),
        k if k.ends_with('s') => k.to_string(),
        k => format!("{k}s"),
    };
    json!({ "type": t, "id": id })
}
