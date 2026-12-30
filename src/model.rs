use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};
use walkdir::WalkDir;

pub const AUDIO_EXT: &[&str] = &[
    "mp3", "flac", "ogg", "oga", "opus", "wav", "m4a", "aac", "mp4", "aiff", "aif", "ancl", "anne", "mid", "midi", "kar",
];

pub fn ext(p: &Path) -> String {
    p.extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase()
}
pub fn is_midi(p: &Path) -> bool {
    matches!(ext(p).as_str(), "mid" | "midi" | "kar")
}
pub fn supported(p: &Path) -> bool {
    AUDIO_EXT.contains(&ext(p).as_str())
}

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
pub struct Track {
    pub id: u64,
    pub path: PathBuf,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub genre: Option<String>,
    pub year: Option<u32>,
    pub track_no: Option<u32>,
    pub duration_secs: f64,
    pub is_midi: bool,
    /// the file's size and modification time when its tags were read, so a file changed outside
    /// GlassAmp (re-tagged, re-encoded) is read again; 0 in libraries saved before this existed
    #[serde(default)]
    pub stamp: u64,
}

/// Size and modification time of a file folded into one number (0 if it can't be read).
pub fn file_stamp(p: &Path) -> u64 {
    fs::metadata(p)
        .ok()
        .map(|m| {
            let t = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos() as u64);
            t ^ m.len().rotate_left(40)
        })
        .unwrap_or(0)
}

impl Track {
    pub fn file_stem(&self) -> String {
        self.path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "Unknown".into())
    }
    /// Title, or the file name when the title tag is missing/empty.
    pub fn display_title(&self) -> String {
        match &self.title {
            Some(t) if !t.trim().is_empty() => t.clone(),
            _ => self.file_stem(),
        }
    }
    /// "Artist • Album", leaving out anything that is absent. None when both are absent.
    pub fn subtitle(&self) -> Option<String> {
        let mut parts = vec![];
        if let Some(a) = &self.artist {
            parts.push(a.clone());
        }
        if let Some(a) = &self.album {
            parts.push(a.clone());
        }
        if parts.is_empty() {
            None
        } else {
            Some(parts.join(" • "))
        }
    }
}

/// A playlist or an album (same shape; albums also use `artist`).
#[derive(Serialize, Deserialize, Clone, Default, Debug)]
pub struct Collection {
    pub id: u64,
    pub name: String,
    pub artist: Option<String>,
    pub tracks: Vec<u64>,
}

#[derive(Serialize, Deserialize, Default)]
pub struct Library {
    pub tracks: Vec<Track>,
    pub playlists: Vec<Collection>,
    pub albums: Vec<Collection>,
    pub next_id: u64,
}

pub fn data_dir() -> PathBuf {
    crate::platform::data_dir()
}

impl Library {
    pub fn load() -> Self {
        let mut lib: Self = fs::read_to_string(data_dir().join("library.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        if lib.refresh_changed() > 0 {
            lib.save();
        }
        lib
    }
    /// Reads the tags again of every file that changed since it was added (or was added before
    /// GlassAmp kept file stamps). Files that are gone are left as they are. Returns how many changed.
    pub fn refresh_changed(&mut self) -> usize {
        let mut n = 0;
        for t in self.tracks.iter_mut() {
            let st = file_stamp(&t.path);
            if st != 0 && st != t.stamp {
                *t = crate::meta::probe(&t.path, t.id);
                n += 1;
            }
        }
        n
    }
    pub fn save(&self) {
        let d = data_dir();
        let _ = fs::create_dir_all(&d);
        if let Ok(s) = serde_json::to_string(self) {
            let tmp = d.join("library.json.tmp");
            if fs::write(&tmp, s).is_ok() {
                let _ = fs::rename(tmp, d.join("library.json"));
            }
        }
    }
    pub fn alloc_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }
    pub fn get(&self, id: u64) -> Option<&Track> {
        self.tracks
            .binary_search_by_key(&id, |t| t.id)
            .ok()
            .map(|i| &self.tracks[i])
    }
    pub fn get_mut(&mut self, id: u64) -> Option<&mut Track> {
        match self.tracks.binary_search_by_key(&id, |t| t.id) {
            Ok(i) => Some(&mut self.tracks[i]),
            Err(_) => None,
        }
    }
    pub fn add_file(&mut self, p: &Path) -> Option<u64> {
        if !supported(p) {
            return None;
        }
        if let Some(t) = self.tracks.iter().find(|t| t.path == p) {
            return Some(t.id);
        }
        let id = self.alloc_id();
        let t = crate::meta::probe(p, id);
        self.tracks.push(t);
        Some(id)
    }
    pub fn add_folder(&mut self, p: &Path) -> usize {
        let mut n = 0;
        for e in WalkDir::new(p).into_iter().filter_map(|e| e.ok()) {
            if e.file_type().is_file() && supported(e.path()) && self.add_file(e.path()).is_some() {
                n += 1;
            }
        }
        n
    }
    pub fn collections(&self, album: bool) -> &Vec<Collection> {
        if album {
            &self.albums
        } else {
            &self.playlists
        }
    }
    pub fn collections_mut(&mut self, album: bool) -> &mut Vec<Collection> {
        if album {
            &mut self.albums
        } else {
            &mut self.playlists
        }
    }
    pub fn new_collection(&mut self, album: bool, name: String, artist: Option<String>) -> u64 {
        let id = self.alloc_id();
        self.collections_mut(album).push(Collection {
            id,
            name,
            artist,
            tracks: vec![],
        });
        id
    }
    pub fn delete_track(&mut self, id: u64) {
        self.tracks.retain(|t| t.id != id);
        for c in self.playlists.iter_mut().chain(self.albums.iter_mut()) {
            c.tracks.retain(|t| *t != id);
        }
    }
    pub fn matching(&self, q: &str) -> Vec<u64> {
        let q = q.trim().to_lowercase();
        self.tracks
            .iter()
            .filter(|t| {
                q.is_empty()
                    || [
                        Some(t.display_title()),
                        t.artist.clone(),
                        t.album.clone(),
                        t.genre.clone(),
                    ]
                    .iter()
                    .flatten()
                    .any(|s| s.to_lowercase().contains(&q))
            })
            .map(|t| t.id)
            .collect()
    }
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub spotify_client_id: String,
    pub auto_switch: bool,
    pub volume: f32,
    pub discord_enabled: bool,
    pub discord_client_id: String,
    pub discord_idle: bool,
    pub discord_cover: bool,
    pub discord_timestamps: bool,
    pub cider_port: u16,
    pub cider_token: String,
    pub viz_enabled: bool,
    pub viz_style: u8,
    pub viz_bars: u32,
    pub viz_gain: f32,
    pub viz_smooth: f32,
    pub viz_peaks: bool,
    pub viz_color: u8,
    pub viz_now: bool,
    pub viz_player_bar: bool,
    pub viz_mini: bool,
    /// visualizer frame rate (24, 30, 50, 60, 72, 90 or 120)
    pub viz_fps: u16,
    pub mini_on_top: bool,
    pub midi_window: f32,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            spotify_client_id: String::new(),
            auto_switch: true,
            volume: 0.8,
            discord_enabled: true,
            discord_client_id: String::new(),
            discord_idle: true,
            discord_cover: true,
            discord_timestamps: true,
            cider_port: 10767,
            cider_token: String::new(),
            viz_enabled: false, // visualizers are opt-in: Settings -> Visualizers
            viz_style: 2,
            viz_bars: 48,
            viz_gain: 0.0,
            viz_smooth: 0.5,
            viz_peaks: true,
            viz_color: 0,
            viz_now: true,
            viz_player_bar: false,
            viz_mini: true,
            viz_fps: 60,
            mini_on_top: true,
            midi_window: 4.0,
        }
    }
}
impl Config {
    pub fn load() -> Self {
        fs::read_to_string(data_dir().join("config.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }
    pub fn save(&self) {
        let d = data_dir();
        let _ = fs::create_dir_all(&d);
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = fs::write(d.join("config.json"), s);
        }
    }
}
