//! Spotify mode: OAuth (PKCE, no client secret), playlists, Web-API playback, process detection.
use rspotify::{model::*, prelude::*, scopes, AuthCodePkceSpotify, Config, Credentials, OAuth};
use std::{
    collections::HashMap,
    error::Error,
    io::Read,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::Sender,
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

pub const REDIRECT: &str = "http://127.0.0.1:8888/callback";

#[derive(Clone)]
pub struct SpPlaylist {
    pub id: String,
    pub name: String,
    pub total: u32,
}
#[derive(Clone)]
pub struct SpTrack {
    pub uri: String,
    pub name: String,
    pub artists: String,
    pub album: String,
    pub secs: u32,
}
#[derive(Clone)]
pub struct SpNow {
    pub title: String,
    pub artists: String,
    pub album: String,
    pub cover_url: Option<String>,
    pub duration_ms: i64,
    pub progress_ms: i64,
    pub playing: bool,
    pub at: Instant,
}
impl SpNow {
    pub fn pos_ms(&self) -> f64 {
        let mut p = self.progress_ms as f64;
        if self.playing {
            p += self.at.elapsed().as_millis() as f64;
        }
        p.min(self.duration_ms as f64)
    }
}

pub enum SpMsg {
    Running(bool),
    LoggedIn(AuthCodePkceSpotify),
    Playlists(Vec<SpPlaylist>),
    Tracks(String, Vec<SpTrack>),
    Now(Option<SpNow>),
    Cover(Vec<u8>),
    DiscordCover(u64, Option<String>),
    CiderConn(crate::cider::Conn),
    CiderNow(Option<crate::cider::CiderNow>),
    CiderQueue(Vec<crate::cider::QueueItem>),
    CiderStatus(String),
    Status(String),
}

#[derive(Default)]
pub struct SpotifyUi {
    pub client: Option<AuthCodePkceSpotify>,
    pub busy: bool,
    pub running: bool,
    pub playlists: Vec<SpPlaylist>,
    pub sel: Option<String>,
    pub tracks: HashMap<String, Vec<SpTrack>>,
    pub now: Option<SpNow>,
    pub cover_url: Option<String>,
    pub active: Arc<AtomicBool>,
    pub status: String,
}

fn make_client(client_id: &str) -> AuthCodePkceSpotify {
    let creds = Credentials::new_pkce(client_id);
    let oauth = OAuth {
        redirect_uri: REDIRECT.into(),
        scopes: scopes!(
            "user-read-playback-state",
            "user-modify-playback-state",
            "user-read-currently-playing",
            "playlist-read-private",
            "playlist-read-collaborative"
        ),
        ..Default::default()
    };
    let config = Config {
        token_cached: true,
        token_refreshing: true,
        cache_path: crate::model::data_dir().join("spotify_token.json"),
        ..Default::default()
    };
    AuthCodePkceSpotify::with_config(creds, oauth, config)
}

/// Cached-token login first; if `interactive`, falls back to the browser flow with a
/// loopback listener on 127.0.0.1:8888.
pub fn login(client_id: String, tx: Sender<SpMsg>, interactive: bool) {
    thread::spawn(move || {
        let _ = std::fs::create_dir_all(crate::model::data_dir());
        let mut sp = make_client(&client_id);
        if let Ok(Some(tok)) = sp.read_token_cache(true) {
            *sp.token.lock().unwrap_or_else(|e| e.into_inner()) = Some(tok);
            if sp.refresh_token().is_ok() {
                let _ = tx.send(SpMsg::LoggedIn(sp));
                return;
            }
        }
        if !interactive {
            return;
        }
        let url = match sp.get_authorize_url(None) {
            Ok(u) => u,
            Err(e) => return drop(tx.send(SpMsg::Status(format!("Login failed: {e}")))),
        };
        let server = match tiny_http::Server::http("127.0.0.1:8888") {
            Ok(s) => s,
            Err(e) => {
                let _ = tx.send(SpMsg::Status(format!("Port 8888 is busy: {e}")));
                return;
            }
        };
        crate::platform::open_url(&url);
        let _ = tx.send(SpMsg::Status("Waiting for you to approve in the browser…".into()));
        let deadline = Instant::now() + Duration::from_secs(180);
        loop {
            match server.recv_timeout(Duration::from_secs(1)) {
                Ok(Some(req)) => {
                    let full = format!("http://127.0.0.1:8888{}", req.url());
                    if let Some(code) = sp.parse_response_code(&full) {
                        let html = "<html><body style='font-family:Segoe UI;background:#1c1b22;color:#e6e0e9;display:grid;place-items:center;height:100vh'><h2>Connected to GlassAmp. You can close this tab.</h2></body></html>";
                        let mut resp = tiny_http::Response::from_string(html);
                        if let Ok(h) = tiny_http::Header::from_bytes(&b"Content-Type"[..], &b"text/html; charset=utf-8"[..]) {
                            resp = resp.with_header(h);
                        }
                        let _ = req.respond(resp);
                        match sp.request_token(&code) {
                            Ok(_) => {
                                let _ = tx.send(SpMsg::LoggedIn(sp));
                            }
                            Err(e) => {
                                let _ = tx.send(SpMsg::Status(format!("Token exchange failed: {e}")));
                            }
                        }
                        return;
                    }
                    let _ = req.respond(tiny_http::Response::empty(404));
                }
                Ok(None) => {
                    if Instant::now() > deadline {
                        let _ = tx.send(SpMsg::Status("Login timed out".into()));
                        return;
                    }
                }
                Err(_) => return,
            }
        }
    });
}

pub fn load_playlists(sp: AuthCodePkceSpotify, tx: Sender<SpMsg>) {
    thread::spawn(move || {
        let mut out = vec![];
        for p in sp.current_user_playlists() {
            match p {
                Ok(p) => out.push(SpPlaylist {
                    id: p.id.id().to_string(),
                    name: p.name,
                    total: p.tracks.total,
                }),
                Err(e) => {
                    let _ = tx.send(SpMsg::Status(format!("Playlists: {e}")));
                    break;
                }
            }
        }
        let _ = tx.send(SpMsg::Playlists(out));
    });
}

pub fn load_tracks(sp: AuthCodePkceSpotify, id: String, tx: Sender<SpMsg>) {
    thread::spawn(move || {
        let Ok(pid) = PlaylistId::from_id(id.clone()) else { return };
        let mut out = vec![];
        for it in sp.playlist_items(pid, None, None) {
            let Ok(it) = it else { break };
            if let Some(PlayableItem::Track(t)) = it.track {
                let Some(tid) = t.id else { continue };
                out.push(SpTrack {
                    uri: tid.uri(),
                    name: t.name,
                    artists: t.artists.iter().map(|a| a.name.clone()).collect::<Vec<_>>().join(", "),
                    album: t.album.name,
                    secs: t.duration.num_seconds().max(0) as u32,
                });
            }
        }
        let _ = tx.send(SpMsg::Tracks(id, out));
    });
}

pub fn start_poller(sp: AuthCodePkceSpotify, tx: Sender<SpMsg>, active: Arc<AtomicBool>) {
    thread::spawn(move || loop {
        thread::sleep(Duration::from_millis(1500));
        if !active.load(Ordering::Relaxed) {
            continue;
        }
        let now = match sp.current_playback(None, None::<Vec<&AdditionalType>>) {
            Ok(Some(cp)) => match cp.item {
                Some(PlayableItem::Track(t)) => Some(SpNow {
                    title: t.name,
                    artists: t.artists.iter().map(|a| a.name.clone()).collect::<Vec<_>>().join(", "),
                    album: t.album.name,
                    cover_url: t.album.images.first().map(|i| i.url.clone()),
                    duration_ms: t.duration.num_milliseconds(),
                    progress_ms: cp.progress.map(|d| d.num_milliseconds()).unwrap_or(0),
                    playing: cp.is_playing,
                    at: Instant::now(),
                }),
                _ => None,
            },
            Ok(None) => None,
            Err(_) => continue,
        };
        if tx.send(SpMsg::Now(now)).is_err() {
            break;
        }
    });
}

pub fn fetch_cover(url: String, tx: Sender<SpMsg>) {
    thread::spawn(move || {
        if let Ok(r) = ureq::get(&url).call() {
            let mut buf = vec![];
            if r.into_reader().take(8_000_000).read_to_end(&mut buf).is_ok() {
                let _ = tx.send(SpMsg::Cover(buf));
            }
        }
    });
}

#[cfg(not(target_os = "android"))]
pub fn watch_process(tx: Sender<SpMsg>) {
    thread::spawn(move || {
        let mut sys = sysinfo::System::new();
        loop {
            sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
            let names: &[&str] = if cfg!(windows) { &["Spotify.exe"] } else { &["spotify", "Spotify"] };
            let r = names.iter().any(|n| sys.processes_by_exact_name(std::ffi::OsStr::new(n)).next().is_some());
            if tx.send(SpMsg::Running(r)).is_err() {
                break;
            }
            thread::sleep(Duration::from_secs(3));
        }
    });
}
#[cfg(target_os = "android")]
pub fn watch_process(_tx: Sender<SpMsg>) {}

/// Run an API call off the UI thread; errors surface as a toast.
pub fn run<F>(sp: &AuthCodePkceSpotify, tx: &Sender<SpMsg>, f: F)
where
    F: FnOnce(&AuthCodePkceSpotify) -> Result<(), Box<dyn Error>> + Send + 'static,
{
    let (sp, tx) = (sp.clone(), tx.clone());
    thread::spawn(move || {
        if let Err(e) = f(&sp) {
            let _ = tx.send(SpMsg::Status(format!("Spotify: {e}")));
        }
    });
}

/// Start a playlist (optionally at a given track) on the active — or first available — device.
pub fn play_in_playlist(sp: &AuthCodePkceSpotify, tx: &Sender<SpMsg>, playlist_id: String, track_uri: Option<String>) {
    run(sp, tx, move |sp| {
        let devices = sp.device()?;
        let dev = devices.iter().find(|d| d.is_active).or(devices.first());
        let Some(dev) = dev else {
            return Err("No Spotify device found — open Spotify on this PC or your phone".into());
        };
        let did = dev.id.clone();
        sp.start_context_playback(
            PlayContextId::Playlist(PlaylistId::from_id(playlist_id)?),
            did.as_deref(),
            track_uri.map(Offset::Uri),
            None,
        )?;
        Ok(())
    });
}
