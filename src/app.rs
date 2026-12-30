use crate::{
    cider::{self, CiderUi, Conn},
    discord::{self, Info, Presence},
    engine::Engine,
    eq::{self, EqPreset, EqState},
    icons::Icons,
    meta,
    midi::{MidiPlayer, MidiScore},
    model::*,
    platform::{self, guard},
    playlist_io,
    skin::{self, Theme},
    spotify::{self, SpMsg, SpotifyUi},
    theme::{self, Scheme},
    viz::Analyzer,
};
use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use image::RgbaImage;
use rand::Rng;
use rspotify::prelude::OAuthClient;
use serde_json::json;
use std::collections::HashMap;
use std::{
    path::{Path, PathBuf},
    sync::{atomic::Ordering, mpsc, Arc},
    time::{Duration, Instant},
};

#[derive(PartialEq, Clone, Copy)]
pub enum Mode {
    Local,
    Spotify,
    Cider,
}
#[derive(PartialEq, Clone, Copy)]
pub enum Page {
    Now,
    Songs,
    Playlists,
    Albums,
    Eq,
    Spotify,
    Cider,
    Appearance,
    Settings,
    Credits,
}
#[derive(PartialEq, Clone, Copy)]
pub enum Repeat {
    Off,
    All,
    One,
}

#[derive(Default)]
pub struct EditState {
    pub id: u64,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub genre: String,
    pub year: String,
    pub track: String,
}

#[derive(Clone)]
pub struct MenuState {
    pub track: u64,
    pub pos: egui::Pos2,
    pub coll: Option<(bool, u64)>,
    pub opened: u64,
}

pub enum Act {
    Play(Vec<u64>, usize),
    Toggle,
    Next,
    Prev,
    Seek(f64),
    Volume(f32, bool),
    Shuffle,
    Repeat,
    Edit(u64),
    OpenMenu(u64, egui::Pos2, Option<(bool, u64)>),
    AddTo(bool, u64, u64),
    RemoveFrom(bool, u64, u64),
    DeleteTrack(u64),
    SpPlay(String, Option<String>),
    SpSelect(String),
    ImportPlaylist,
    Export(bool, u64),
    DeleteCollection(bool, u64),
    AddFiles(Option<(bool, u64)>),
    AddFolder,
    NewCollection(bool),
    Login,
    SetMode(Mode),
    ThemePreset(usize),
    ThemeSave,
    ThemeLoad(PathBuf),
    ThemeImport,
    ThemeExport,
    ThemeDelete(PathBuf),
    PickFont(bool),
    PickBg,
    ClearBg,
    OpenUrl(String),
    EqPreset(usize),
    EqLoadSaved(PathBuf),
    EqSave,
    EqImport,
    EqExport,
    EqDelete(PathBuf),
    EqReset,
    CiderPlayUrl(String),
    CiderPlayItem(String, String),
    ToggleMini,
    TogglePin,
}

pub struct Display {
    pub title: String,
    pub sub: Option<String>,
    pub pos: f64,
    pub dur: f64,
    pub playing: bool,
}

pub struct App {
    pub lib: Library,
    pub cfg: Config,
    pub engine: Option<Engine>,
    pub midi: Option<MidiPlayer>,
    pub score: Option<Arc<MidiScore>>,
    pub mode: Mode,
    pub page: Page,
    pub queue: Vec<u64>,
    pub qpos: usize,
    pub current: Option<u64>,
    pub started: Instant,
    pub shuffle: bool,
    pub repeat: Repeat,
    pub volume: f32,
    pub search: String,
    pub cover: Option<TextureHandle>,
    pub cover_img: Option<RgbaImage>,
    pub scheme: Scheme,
    pub sel_playlist: Option<u64>,
    pub sel_album: Option<u64>,
    pub new_name: String,
    pub new_artist: String,
    pub edit: Option<EditState>,
    pub menu: Option<MenuState>,
    pub toast: Option<(String, Instant)>,
    pub sp: SpotifyUi,
    pub cider: CiderUi,
    pub startup_files: Vec<PathBuf>,
    pub viz: Analyzer,
    pub mini: bool,
    pub normal_size: Option<egui::Vec2>,
    pub tx: mpsc::Sender<SpMsg>,
    pub rx: mpsc::Receiver<SpMsg>,
    pub seek_drag: Option<f64>,
    pub frame_no: u64,
    pub compact: bool,
    // appearance
    pub rs: Option<egui_wgpu_alias::RenderState>,
    pub icons: Icons,
    pub logo: Option<TextureHandle>,
    pub ethan: Option<TextureHandle>,
    // equalizer
    pub eq: EqState,
    pub eq_dirty: bool,
    pub eq_changed_at: Option<Instant>,
    pub eq_builtin: Vec<EqPreset>,
    pub saved_eq: Vec<(String, PathBuf)>,
    pub eq_name: String,
    pub theme: Theme,
    pub cover_hue: Option<f32>,
    pub theme_dirty: bool,
    pub fonts_dirty: bool,
    pub wall_dirty: bool,
    pub wall_img: Option<RgbaImage>,
    pub backdrop_dirty: bool,
    pub backdrop_at: Instant,
    pub font_list: Vec<(String, PathBuf)>,
    pub saved_themes: Vec<(String, PathBuf)>,
    pub embed_bg: bool,
    pub last_title: String,
    pub theme_changed_at: Option<Instant>,
    // discord
    pub dc: Option<Presence>,
    pub dc_id: String,
    pub dc_last: Option<(u8, u64, bool, i64, bool)>,
    pub dc_last_at: Instant,
    pub dc_covers: HashMap<u64, Option<String>>,
    // media keys / playerctl
    #[cfg(target_os = "linux")]
    pub mpris: Option<crate::mpris::Mpris>,
}

mod egui_wgpu_alias {
    pub use eframe::egui_wgpu::RenderState;
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = &cc.egui_ctx;
        let rs = cc.wgpu_render_state.clone();
        if let Some(rs) = &rs {
            egui_glass::init(rs, 1);
        }
        let cfg = Config::load();
        let th = Theme::load(&platform::data_dir().join("current.gat")).unwrap_or_default();
        theme::install_fonts(ctx, &th.font_path, &th.title_font_path);
        let scheme = Scheme::build(&th, None);
        theme::apply(ctx, &scheme);
        ctx.set_zoom_factor(th.ui_scale.clamp(0.6, 2.0));
        let logo = image::load_from_memory(crate::LOGO_PNG).ok().map(|i| {
            let i = i.to_rgba8();
            let ci = ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], i.as_raw());
            ctx.load_texture("logo", ci, TextureOptions::LINEAR)
        });
        let ethan = image::load_from_memory(crate::ETHAN_PNG).ok().map(|i| {
            let i = i.to_rgba8();
            let ci = ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], i.as_raw());
            ctx.load_texture("ethan", ci, TextureOptions::LINEAR)
        });
        let (tx, rx) = mpsc::channel();
        let cider_ui = CiderUi::default();
        *cider_ui.settings.lock().unwrap_or_else(|e| e.into_inner()) = cider::Settings { port: cfg.cider_port, token: cfg.cider_token.trim().to_string() };
        cider::start(tx.clone(), cider_ui.active.clone(), cider_ui.queue_wanted.clone(), cider_ui.settings.clone());
        let mut cider_ui = cider_ui;
        cider_ui.port_text = cfg.cider_port.to_string();
        let startup_files: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).filter(|p| p.exists()).collect();
        spotify::watch_process(tx.clone());
        if !cfg.spotify_client_id.is_empty() {
            spotify::login(cfg.spotify_client_id.clone(), tx.clone(), false);
        }
        let engine = Engine::new();
        let eq_state = EqState::load();
        if let Some(e) = &engine {
            e.set_eq(eq_state.enabled, eq_state.preamp, &eq_state.gains);
        }
        let old = Instant::now().checked_sub(Duration::from_secs(10)).unwrap_or_else(Instant::now);
        Self {
            lib: Library::load(),
            volume: cfg.volume,
            cfg,
            engine,
            midi: None,
            score: None,
            mode: Mode::Local,
            page: Page::Songs,
            queue: vec![],
            qpos: 0,
            current: None,
            started: Instant::now(),
            shuffle: false,
            repeat: Repeat::Off,
            search: String::new(),
            cover: None,
            cover_img: None,
            scheme,
            sel_playlist: None,
            sel_album: None,
            new_name: String::new(),
            new_artist: String::new(),
            edit: None,
            menu: None,
            toast: None,
            sp: SpotifyUi::default(),
            cider: cider_ui,
            startup_files,
            #[cfg(target_os = "linux")]
            mpris: crate::mpris::Mpris::new(ctx),
            viz: Analyzer::new(),
            mini: false,
            normal_size: None,
            tx,
            rx,
            seek_drag: None,
            frame_no: 0,
            compact: false,
            rs,
            icons: Icons::load(ctx),
            logo,
            ethan,
            eq: eq_state,
            eq_dirty: false,
            eq_changed_at: None,
            eq_builtin: eq::builtins(),
            saved_eq: eq::list_saved(),
            eq_name: String::new(),
            theme: th,
            cover_hue: None,
            theme_dirty: true,
            fonts_dirty: false,
            wall_dirty: true,
            wall_img: None,
            backdrop_dirty: true,
            backdrop_at: old,
            font_list: skin::system_fonts(),
            saved_themes: skin::list_saved(),
            embed_bg: false,
            last_title: String::new(),
            theme_changed_at: None,
            dc: None,
            dc_id: String::new(),
            dc_last: None,
            dc_last_at: old,
            dc_covers: HashMap::new(),
        }
    }

    pub fn say(&mut self, m: impl Into<String>) {
        self.toast = Some((m.into(), Instant::now()));
    }
    pub fn brand(&self) -> String {
        if self.theme.glass { "GlassAmp".into() } else { "Amp".into() }
    }

    // ------------------------------------------------------------ theming
    fn set_cover(&mut self, ctx: &Context, bytes: Option<Vec<u8>>) {
        let mut hue = None;
        self.cover = None;
        self.cover_img = None;
        if let Some(b) = bytes {
            if let Some(Ok(img)) = guard(|| image::load_from_memory(&b)) {
                let th = img.thumbnail(256, 256).to_rgba8();
                let (w, h) = (th.width() as usize, th.height() as usize);
                let (mut r, mut g, mut bl, mut n) = (0u64, 0u64, 0u64, 0u64);
                for px in th.pixels().step_by(7) {
                    r += px[0] as u64;
                    g += px[1] as u64;
                    bl += px[2] as u64;
                    n += 1;
                }
                if n > 0 {
                    hue = theme::hue_of((r / n) as u8, (g / n) as u8, (bl / n) as u8);
                }
                let ci = ColorImage::from_rgba_unmultiplied([w, h], th.as_raw());
                self.cover = Some(ctx.load_texture("cover", ci, TextureOptions::LINEAR));
                self.cover_img = Some(th);
            }
        }
        self.cover_hue = hue;
        self.theme_dirty = true;
    }

    fn load_wall(&mut self) {
        self.wall_img = None;
        let Some(bytes) = self.theme.bg_image.bytes() else { return };
        match guard(|| image::load_from_memory(&bytes)) {
            Some(Ok(img)) => self.wall_img = Some(img.thumbnail(1280, 720).to_rgba8()),
            _ => self.say("Couldn't read that background image"),
        }
    }

    fn refresh_theme(&mut self, ctx: &Context) {
        if self.fonts_dirty {
            theme::install_fonts(ctx, &self.theme.font_path, &self.theme.title_font_path);
            self.fonts_dirty = false;
        }
        if self.wall_dirty {
            self.load_wall();
            self.wall_dirty = false;
        }
        self.scheme = Scheme::build(&self.theme, self.cover_hue);
        theme::apply(ctx, &self.scheme);
        ctx.set_zoom_factor(self.theme.ui_scale.clamp(0.6, 2.0));
        self.theme_dirty = false;
        self.backdrop_dirty = true;
        self.theme_changed_at = Some(Instant::now());
    }

    /// Re-renders the picture that the glass refracts (throttled; it is re-uploaded to the GPU).
    fn rebuild_backdrop(&mut self, ctx: &Context) {
        let Some(rs) = &self.rs else { return };
        let img = theme::compose_backdrop(&self.theme, &self.scheme, self.cover_img.as_ref(), self.wall_img.as_ref());
        egui_glass::set_backdrop(ctx, rs, &img);
        self.backdrop_dirty = false;
        self.backdrop_at = Instant::now();
    }

    fn load_theme_file(&mut self, p: &Path) {
        match Theme::load(p) {
            Ok(t) => {
                let n = t.name.clone();
                self.theme = t;
                self.theme_dirty = true;
                self.fonts_dirty = true;
                self.wall_dirty = true;
                self.say(format!("Loaded theme “{n}”"));
            }
            Err(e) => self.say(e),
        }
    }

    pub fn push_cider_settings(&self) {
        *self.cider.settings.lock().unwrap_or_else(|e| e.into_inner()) = cider::Settings { port: self.cfg.cider_port, token: self.cfg.cider_token.trim().to_string() };
    }

    /// Files passed on the command line ("Open with", `glassamp song.flac`).
    fn open_startup_files(&mut self, ctx: &Context) {
        let files = std::mem::take(&mut self.startup_files);
        let mut ids: Vec<u64> = vec![];
        for p in files {
            if p.is_file() && supported(&p) {
                if let Some(id) = self.lib.add_file(&p) {
                    ids.push(id);
                }
            } else {
                self.add_path(&p);
            }
        }
        self.lib.save();
        if !ids.is_empty() {
            self.apply(ctx, Act::Play(ids, 0));
        }
    }

    pub fn push_eq(&self) {
        if let Some(e) = &self.engine {
            e.set_eq(self.eq.enabled, self.eq.preamp, &self.eq.gains);
        }
    }

    fn save_current_theme(&self) {
        let _ = self.theme.save(&platform::data_dir().join("current.gat"));
    }

    // ----------------------------------------------------- discord presence
    fn sync_presence(&mut self) {
        let own = self.cfg.discord_client_id.trim();
        let id = if own.is_empty() { discord::DEFAULT_APP_ID.to_string() } else { own.to_string() };
        if !self.cfg.discord_enabled || id.is_empty() || platform::ANDROID {
            if let Some(p) = self.dc.take() {
                p.clear();
            }
            self.dc_last = None;
            return;
        }
        if self.dc.is_none() || self.dc_id != id {
            self.dc = Some(Presence::new(id.clone()));
            self.dc_id = id;
            self.dc_last = None;
        }
        let brand = self.brand();
        let ready = self.dc_last_at.elapsed() >= Duration::from_secs(4); // Discord rate-limits updates
        // Spotify and Cider show their own presence, so GlassAmp's is cleared in those modes.
        if self.mode != Mode::Local {
            if self.dc_last.map(|k| k.0) != Some(0) {
                if let Some(p) = &self.dc {
                    p.clear();
                }
                self.dc_last = Some((0, 0, false, 0, false));
                self.dc_last_at = Instant::now();
            }
            return;
        }
        let disp = self.display();
        match (self.current, disp) {
            (Some(tid), Some(d)) => {
                let Some(t) = self.lib.get(tid).cloned() else { return };
                let want_cover = self.cfg.discord_cover;
                if want_cover && !self.dc_covers.contains_key(&tid) {
                    self.dc_covers.insert(tid, None);
                    if let Some(a) = &t.artist {
                        discord::lookup_cover(tid, a.clone(), t.display_title(), self.tx.clone());
                    }
                }
                let cover = if want_cover { self.dc_covers.get(&tid).cloned().flatten() } else { None };
                let start = discord::unix_now() - d.pos as i64;
                let key = (2u8, tid, d.playing, if d.playing { start } else { 0 }, cover.is_some());
                let changed = match self.dc_last {
                    Some(k) => k.0 != key.0 || k.1 != key.1 || k.2 != key.2 || k.4 != key.4 || (key.3 - k.3).abs() > 2,
                    None => true,
                };
                if changed && ready {
                    let info = Info {
                        title: t.display_title(),
                        artist: t.artist.clone(),
                        album: t.album.clone(),
                        cover,
                        pos: d.pos,
                        dur: d.dur,
                        playing: d.playing,
                    };
                    if let Some(p) = &self.dc {
                        p.set(discord::activity(&brand, Some(&info), self.cfg.discord_timestamps));
                    }
                    self.dc_last = Some(key);
                    self.dc_last_at = Instant::now();
                }
            }
            _ => {
                let key = if self.cfg.discord_idle { (1u8, 0u64, false, 0i64, false) } else { (0u8, 0u64, false, 0i64, false) };
                if self.dc_last != Some(key) && ready {
                    if let Some(p) = &self.dc {
                        if key.0 == 1 {
                            p.set(discord::activity(&brand, None, false));
                        } else {
                            p.clear();
                        }
                    }
                    self.dc_last = Some(key);
                    self.dc_last_at = Instant::now();
                }
            }
        }
    }

    /// What MPRIS (media keys, playerctl) should show: title, artist, album and the play state.
    #[cfg(target_os = "linux")]
    fn mpris_now(&self) -> Option<(String, Option<String>, Option<String>, Display)> {
        let d = self.display()?;
        let (artist, album) = match (self.mode, self.current.and_then(|id| self.lib.get(id))) {
            (Mode::Local, Some(t)) => (t.artist.clone(), t.album.clone()),
            _ => (d.sub.clone(), None),
        };
        Some((d.title.clone(), artist, album, d))
    }

    #[cfg(target_os = "linux")]
    fn sync_mpris(&mut self, ctx: &Context) {
        let Some(mut m) = self.mpris.take() else { return };
        let n = self.mpris_now();
        let view = |n: &Option<(String, Option<String>, Option<String>, Display)>| {
            n.as_ref().map(|(t, ar, al, d)| (t.clone(), ar.clone(), al.clone(), d.pos, d.dur, d.playing))
        };
        let v = view(&n);
        let now = v.as_ref().map(|(t, ar, al, pos, dur, playing)| crate::mpris::Now {
            title: t,
            artist: ar.as_deref(),
            album: al.as_deref(),
            pos: *pos,
            dur: *dur,
            playing: *playing,
        });
        let acts = m.actions(now.as_ref());
        let acted = !acts.is_empty();
        for a in acts {
            self.apply(ctx, a);
        }
        let n = if acted { self.mpris_now() } else { n };
        let v = view(&n);
        let now = v.as_ref().map(|(t, ar, al, pos, dur, playing)| crate::mpris::Now {
            title: t,
            artist: ar.as_deref(),
            album: al.as_deref(),
            pos: *pos,
            dur: *dur,
            playing: *playing,
        });
        m.publish(now.as_ref());
        self.mpris = Some(m);
    }

    // ----------------------------------------------------------- playback
    pub fn position(&self) -> f64 {
        match self.mode {
            Mode::Local => {
                if let Some(m) = &self.midi {
                    m.pos()
                } else if let Some(e) = &self.engine {
                    e.pos()
                } else {
                    0.0
                }
            }
            Mode::Spotify => self.sp.now.as_ref().map_or(0.0, |n| n.pos_ms() / 1000.0),
            Mode::Cider => self.cider.now.as_ref().map_or(0.0, |n| n.pos_ms() / 1000.0),
        }
    }

    pub fn display(&self) -> Option<Display> {
        match self.mode {
            Mode::Local => {
                let t = self.lib.get(self.current?)?;
                let paused = self.midi.as_ref().map_or_else(
                    || self.engine.as_ref().map_or(true, |e| e.is_paused()),
                    |m| m.is_paused(),
                );
                let dur = if t.duration_secs > 0.0 { t.duration_secs } else { self.score.as_ref().map_or(0.0, |s| s.length) };
                Some(Display { title: t.display_title(), sub: t.subtitle(), pos: self.position(), dur, playing: !paused })
            }
            Mode::Spotify => {
                let n = self.sp.now.as_ref()?;
                let sub = [n.artists.as_str(), n.album.as_str()]
                    .iter()
                    .filter(|s| !s.is_empty())
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(" • ");
                Some(Display {
                    title: if n.title.is_empty() { "Unknown".into() } else { n.title.clone() },
                    sub: if sub.is_empty() { None } else { Some(sub) },
                    pos: n.pos_ms() / 1000.0,
                    dur: n.duration_ms as f64 / 1000.0,
                    playing: n.playing,
                })
            }
            Mode::Cider => {
                let n = self.cider.now.as_ref()?;
                let sub = [n.artists.as_str(), n.album.as_str()]
                    .iter()
                    .filter(|s| !s.is_empty())
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(" • ");
                Some(Display {
                    title: if n.title.is_empty() { "Unknown".into() } else { n.title.clone() },
                    sub: if sub.is_empty() { None } else { Some(sub) },
                    pos: n.pos_ms() / 1000.0,
                    dur: n.duration_ms as f64 / 1000.0,
                    playing: n.playing,
                })
            }
        }
    }

    fn stop_local(&mut self) {
        if let Some(e) = &mut self.engine {
            e.stop();
        }
        self.midi = None;
        self.score = None;
        self.current = None;
    }

    fn play_track(&mut self, ctx: &Context, id: u64) {
        let Some(t) = self.lib.get(id).cloned() else { return };
        self.stop_local();
        if !t.path.exists() {
            self.say(format!("File not found: {}", t.path.display()));
            return;
        }
        if t.is_midi {
            match crate::midi::load(&t.path) {
                Ok(sc) => {
                    let sc = Arc::new(sc);
                    self.midi = Some(MidiPlayer::start(sc.clone(), self.volume));
                    self.score = Some(sc);
                }
                Err(e) => return self.say(format!("MIDI error: {e}")),
            }
        } else if let Some(e) = &mut self.engine {
            if let Err(err) = e.play(&t.path, self.volume) {
                return self.say(format!("{}: {err}", t.display_title()));
            }
        } else {
            return self.say("No audio output device");
        }
        self.current = Some(id);
        self.started = Instant::now();
        self.set_cover(ctx, meta::cover(&t.path));
    }

    fn step(&mut self, ctx: &Context, dir: i32, auto: bool) {
        let n = self.queue.len();
        if n == 0 {
            return;
        }
        if auto && self.repeat == Repeat::One {
            if let Some(id) = self.queue.get(self.qpos).copied() {
                return self.play_track(ctx, id);
            }
        }
        if !auto && dir < 0 && self.position() > 3.0 {
            return self.do_seek(0.0);
        }
        let next = if self.shuffle && n > 1 {
            loop {
                let r = rand::thread_rng().gen_range(0..n);
                if r != self.qpos {
                    break r;
                }
            }
        } else if dir > 0 {
            if self.qpos + 1 < n {
                self.qpos + 1
            } else if self.repeat == Repeat::All || !auto {
                0
            } else {
                self.stop_local();
                return;
            }
        } else if self.qpos > 0 {
            self.qpos - 1
        } else {
            n - 1
        };
        self.qpos = next;
        if let Some(id) = self.queue.get(next).copied() {
            self.play_track(ctx, id);
        }
    }

    fn do_seek(&mut self, secs: f64) {
        match self.mode {
            Mode::Local => {
                if let Some(m) = &self.midi {
                    m.seek(secs)
                } else if let Some(e) = &self.engine {
                    e.seek(secs)
                }
            }
            Mode::Spotify => {
                if let Some(c) = self.sp.client.clone() {
                    let ms = (secs * 1000.0) as i64;
                    if let Some(n) = &mut self.sp.now {
                        n.progress_ms = ms;
                        n.at = Instant::now();
                    }
                    spotify::run(&c, &self.tx, move |sp| {
                        sp.seek_track(chrono::Duration::milliseconds(ms), None)?;
                        Ok(())
                    });
                }
            }
            Mode::Cider => {
                if let Some(n) = &mut self.cider.now {
                    n.progress_ms = (secs * 1000.0) as i64;
                    n.at = Instant::now();
                }
                cider::call(&self.tx, &self.cider.settings, "/seek".into(), Some(json!({ "position": secs })));
            }
        }
    }

    pub fn set_mode(&mut self, m: Mode) {
        if m == self.mode {
            return;
        }
        // stop whatever plays in the mode we are leaving
        match self.mode {
            Mode::Local => {
                if let Some(mp) = &self.midi {
                    if !mp.is_paused() {
                        mp.toggle()
                    }
                }
                if let Some(e) = &mut self.engine {
                    if !e.is_paused() {
                        e.toggle()
                    }
                }
            }
            Mode::Spotify => {
                if let (Some(c), true) = (self.sp.client.clone(), self.sp.now.as_ref().map_or(false, |n| n.playing)) {
                    spotify::run(&c, &self.tx, |sp| {
                        sp.pause_playback(None)?;
                        Ok(())
                    });
                }
            }
            Mode::Cider => {
                if self.cider.now.as_ref().map_or(false, |n| n.playing) {
                    cider::call(&self.tx, &self.cider.settings, "/pause".into(), None);
                }
            }
        }
        self.mode = m;
        self.sp.active.store(m == Mode::Spotify, Ordering::Relaxed);
        self.cider.active.store(m == Mode::Cider, Ordering::Relaxed);
        if m == Mode::Spotify && self.page != Page::Settings {
            self.page = Page::Spotify;
        }
        if m == Mode::Cider && self.page != Page::Settings {
            self.page = Page::Cider;
        }
        if m == Mode::Local && matches!(self.page, Page::Spotify | Page::Cider) {
            self.page = Page::Songs;
        }
    }

    // --------------------------------------------------------- per-frame
    pub fn pump(&mut self, ctx: &Context) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                SpMsg::Running(r) => {
                    let was = self.sp.running;
                    self.sp.running = r;
                    if r && !was && self.sp.client.is_some() && self.cfg.auto_switch {
                        self.set_mode(Mode::Spotify);
                    }
                    if !r && was && self.mode == Mode::Spotify {
                        self.set_mode(Mode::Local);
                    }
                }
                SpMsg::LoggedIn(c) => {
                    let first = self.sp.client.is_none();
                    self.sp.busy = false;
                    self.sp.status = "Connected".into();
                    spotify::load_playlists(c.clone(), self.tx.clone());
                    if first {
                        spotify::start_poller(c.clone(), self.tx.clone(), self.sp.active.clone());
                    }
                    self.sp.client = Some(c);
                    if self.sp.running && self.cfg.auto_switch {
                        self.set_mode(Mode::Spotify);
                    }
                }
                SpMsg::Playlists(v) => self.sp.playlists = v,
                SpMsg::Tracks(id, v) => {
                    self.sp.tracks.insert(id, v);
                }
                SpMsg::Now(n) => {
                    if let Some(x) = &n {
                        if x.cover_url != self.sp.cover_url {
                            self.sp.cover_url = x.cover_url.clone();
                            match &x.cover_url {
                                Some(u) => spotify::fetch_cover(u.clone(), self.tx.clone()),
                                None => self.set_cover(ctx, None),
                            }
                        }
                    }
                    self.sp.now = n;
                }
                SpMsg::Cover(b) => {
                    if self.mode != Mode::Local {
                        self.set_cover(ctx, Some(b));
                    }
                }
                SpMsg::CiderConn(c) => {
                    let was = self.cider.conn;
                    self.cider.conn = c;
                    if c == Conn::Ready && was != Conn::Ready && self.cfg.auto_switch {
                        self.set_mode(Mode::Cider);
                    }
                    if c != Conn::Ready && self.mode == Mode::Cider {
                        self.set_mode(Mode::Local);
                    }
                }
                SpMsg::CiderNow(n) => {
                    if let Some(x) = &n {
                        if x.cover_url != self.cider.cover_url {
                            self.cider.cover_url = x.cover_url.clone();
                            match &x.cover_url {
                                Some(u) => spotify::fetch_cover(u.clone(), self.tx.clone()),
                                None => self.set_cover(ctx, None),
                            }
                        }
                    }
                    self.cider.now = n;
                }
                SpMsg::CiderQueue(q) => self.cider.queue = q,
                SpMsg::CiderStatus(s) => {
                    self.cider.status = s.clone();
                    self.say(s);
                }
                SpMsg::DiscordCover(id, url) => {
                    self.dc_covers.insert(id, url);
                }
                SpMsg::Status(s) => {
                    self.sp.busy = false;
                    self.sp.status = s.clone();
                    self.say(s);
                }
            }
        }

        if let Some(m) = &self.midi {
            if let Some(e) = m.take_error() {
                self.say(e);
            }
        }

        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        if !dropped.is_empty() {
            for p in dropped {
                self.add_path(&p);
            }
            self.lib.save();
        }

        if !ctx.egui_wants_keyboard_input() {
            let (sp, nx, pv) = ctx.input(|i| {
                (
                    i.key_pressed(egui::Key::Space),
                    i.modifiers.ctrl && i.key_pressed(egui::Key::ArrowRight),
                    i.modifiers.ctrl && i.key_pressed(egui::Key::ArrowLeft),
                )
            });
            if sp {
                self.apply(ctx, Act::Toggle)
            }
            if nx {
                self.apply(ctx, Act::Next)
            }
            if pv {
                self.apply(ctx, Act::Prev)
            }
            if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::M)) {
                self.apply(ctx, Act::ToggleMini)
            }
        }

        if self.mode == Mode::Local && self.current.is_some() && self.started.elapsed() > Duration::from_millis(800) {
            let fin = if let Some(m) = &self.midi {
                m.finished()
            } else {
                self.engine.as_ref().map_or(false, |e| e.finished())
            };
            if fin {
                self.step(ctx, 1, true);
            }
        }
        if let Some((_, t)) = &self.toast {
            if t.elapsed() > Duration::from_secs(4) {
                self.toast = None;
            }
        }
    }

    fn add_path(&mut self, p: &Path) {
        if p.is_dir() {
            let n = self.lib.add_folder(p);
            self.say(format!("Added {n} tracks"));
        } else if matches!(ext(p).as_str(), "wpl" | "m3u" | "m3u8") {
            self.import_playlist(p);
        } else if self.lib.add_file(p).is_none() {
            self.say("Unsupported file type");
        }
    }

    fn import_playlist(&mut self, p: &Path) {
        match playlist_io::import(p) {
            Ok(imp) => {
                let total = imp.files.len();
                let ids: Vec<u64> = imp.files.iter().filter_map(|f| self.lib.add_file(f)).collect();
                let id = self.lib.new_collection(false, imp.name.clone(), None);
                let n = ids.len();
                if let Some(c) = self.lib.playlists.iter_mut().find(|c| c.id == id) {
                    c.tracks = ids;
                }
                self.sel_playlist = Some(id);
                self.page = Page::Playlists;
                self.lib.save();
                self.say(format!("Imported “{}”: {n} of {total} tracks found", imp.name));
            }
            Err(e) => self.say(format!("Import failed: {e}")),
        }
    }

    // ------------------------------------------------------------ actions
    pub fn apply(&mut self, ctx: &Context, a: Act) {
        match a {
            Act::Play(ids, i) => {
                if self.mode != Mode::Local {
                    self.set_mode(Mode::Local);
                }
                self.queue = ids;
                self.qpos = i;
                if let Some(id) = self.queue.get(i).copied() {
                    self.play_track(ctx, id);
                }
            }
            Act::Toggle => match self.mode {
                Mode::Local => {
                    if self.current.is_none() {
                        if let Some(id) = self.queue.get(self.qpos.min(self.queue.len().saturating_sub(1))).copied() {
                            self.play_track(ctx, id);
                        }
                    } else if let Some(m) = &self.midi {
                        m.toggle();
                    } else if let Some(e) = &mut self.engine {
                        e.toggle();
                    }
                }
                Mode::Spotify => {
                    if let Some(c) = self.sp.client.clone() {
                        let playing = self.sp.now.as_ref().map_or(false, |n| n.playing);
                        if let Some(n) = &mut self.sp.now {
                            n.progress_ms = n.pos_ms() as i64;
                            n.at = Instant::now();
                            n.playing = !playing;
                        }
                        spotify::run(&c, &self.tx, move |sp| {
                            if playing {
                                sp.pause_playback(None)?;
                            } else {
                                sp.resume_playback(None, None)?;
                            }
                            Ok(())
                        });
                    }
                }
                Mode::Cider => {
                    if let Some(n) = &mut self.cider.now {
                        n.progress_ms = n.pos_ms() as i64;
                        n.at = Instant::now();
                        n.playing = !n.playing;
                    }
                    cider::call(&self.tx, &self.cider.settings, "/playpause".into(), None);
                }
            },
            Act::Next | Act::Prev => {
                let dir = if matches!(a, Act::Next) { 1 } else { -1 };
                match self.mode {
                    Mode::Local => self.step(ctx, dir, false),
                    Mode::Spotify => {
                        if let Some(c) = self.sp.client.clone() {
                            spotify::run(&c, &self.tx, move |sp| {
                                if dir > 0 {
                                    sp.next_track(None)?
                                } else {
                                    sp.previous_track(None)?
                                }
                                Ok(())
                            });
                        }
                    }
                    Mode::Cider => {
                        let p = if dir > 0 { "/next" } else { "/previous" };
                        cider::call(&self.tx, &self.cider.settings, p.to_string(), None);
                    }
                }
            }
            Act::Seek(s) => self.do_seek(s),
            Act::Volume(v, fin) => {
                self.volume = v;
                self.cfg.volume = v;
                if let Some(e) = &self.engine {
                    e.set_volume(v);
                }
                if let Some(m) = &self.midi {
                    m.set_volume(v);
                }
                if fin {
                    self.cfg.save();
                    if self.mode == Mode::Cider {
                        cider::call(&self.tx, &self.cider.settings, "/volume".into(), Some(json!({ "volume": v })));
                    }
                    if let (Mode::Spotify, Some(c)) = (self.mode, self.sp.client.clone()) {
                        let pct = (v * 100.0) as u8;
                        spotify::run(&c, &self.tx, move |sp| {
                            sp.volume(pct, None)?;
                            Ok(())
                        });
                    }
                }
            }
            Act::Shuffle => {
                self.shuffle = !self.shuffle;
                if self.mode == Mode::Cider {
                    cider::call(&self.tx, &self.cider.settings, "/toggle-shuffle".into(), None);
                }
                if let (Mode::Spotify, Some(c)) = (self.mode, self.sp.client.clone()) {
                    let s = self.shuffle;
                    spotify::run(&c, &self.tx, move |sp| {
                        sp.shuffle(s, None)?;
                        Ok(())
                    });
                }
            }
            Act::Repeat => {
                if self.mode == Mode::Cider {
                    cider::call(&self.tx, &self.cider.settings, "/toggle-repeat".into(), None);
                }
                self.repeat = match self.repeat {
                    Repeat::Off => Repeat::All,
                    Repeat::All => Repeat::One,
                    Repeat::One => Repeat::Off,
                };
                if let (Mode::Spotify, Some(c)) = (self.mode, self.sp.client.clone()) {
                    let st = match self.repeat {
                        Repeat::Off => rspotify::model::RepeatState::Off,
                        Repeat::All => rspotify::model::RepeatState::Context,
                        Repeat::One => rspotify::model::RepeatState::Track,
                    };
                    spotify::run(&c, &self.tx, move |sp| {
                        sp.repeat(st, None)?;
                        Ok(())
                    });
                }
            }
            Act::Edit(id) => {
                if let Some(t) = self.lib.get(id) {
                    self.edit = Some(EditState {
                        id,
                        title: t.title.clone().unwrap_or_default(),
                        artist: t.artist.clone().unwrap_or_default(),
                        album: t.album.clone().unwrap_or_default(),
                        genre: t.genre.clone().unwrap_or_default(),
                        year: t.year.map(|y| y.to_string()).unwrap_or_default(),
                        track: t.track_no.map(|y| y.to_string()).unwrap_or_default(),
                    });
                }
            }
            Act::OpenMenu(track, pos, coll) => {
                self.menu = Some(MenuState { track, pos, coll, opened: self.frame_no });
            }
            Act::AddTo(album, cid, tid) => {
                if let Some(c) = self.lib.collections_mut(album).iter_mut().find(|c| c.id == cid) {
                    if !c.tracks.contains(&tid) {
                        c.tracks.push(tid);
                    }
                    let name = c.name.clone();
                    self.lib.save();
                    self.say(format!("Added to “{name}”"));
                }
            }
            Act::RemoveFrom(album, cid, tid) => {
                if let Some(c) = self.lib.collections_mut(album).iter_mut().find(|c| c.id == cid) {
                    c.tracks.retain(|t| *t != tid);
                }
                self.lib.save();
            }
            Act::DeleteTrack(id) => {
                if self.current == Some(id) {
                    self.stop_local();
                }
                self.lib.delete_track(id);
                self.lib.save();
            }
            Act::SpPlay(pl, uri) => {
                self.set_mode(Mode::Spotify);
                if let Some(c) = self.sp.client.clone() {
                    spotify::play_in_playlist(&c, &self.tx, pl, uri);
                }
            }
            Act::SpSelect(id) => {
                if !self.sp.tracks.contains_key(&id) {
                    if let Some(c) = self.sp.client.clone() {
                        spotify::load_tracks(c, id.clone(), self.tx.clone());
                    }
                }
                self.sp.sel = Some(id);
            }
            Act::ImportPlaylist => {
                if let Some(p) = platform::pick_file("Playlists (WMP .wpl, .m3u)", &["wpl", "m3u", "m3u8"]) {
                    self.import_playlist(&p);
                }
            }
            Act::Export(album, cid) => {
                if let Some(c) = self.lib.collections(album).iter().find(|c| c.id == cid).cloned() {
                    if let Some(p) = platform::save_file(&format!("{}.wpl", c.name), "Playlist (.wpl / .m3u8)", &["wpl", "m3u8", "m3u"]) {
                        let files: Vec<PathBuf> = c.tracks.iter().filter_map(|t| self.lib.get(*t).map(|t| t.path.clone())).collect();
                        match playlist_io::export(&p, &c.name, &files) {
                            Ok(_) => self.say(format!("Exported {} tracks", files.len())),
                            Err(e) => self.say(format!("Export failed: {e}")),
                        }
                    }
                }
            }
            Act::DeleteCollection(album, cid) => {
                self.lib.collections_mut(album).retain(|c| c.id != cid);
                if album {
                    self.sel_album = None
                } else {
                    self.sel_playlist = None
                }
                self.lib.save();
            }
            Act::AddFiles(target) => {
                let files = platform::pick_files("Audio & MIDI", AUDIO_EXT);
                if files.is_empty() && platform::ANDROID {
                    return self.say("No file picker on Android yet: use “Scan Music folder”");
                }
                if !files.is_empty() {
                    let ids: Vec<u64> = files.iter().filter_map(|f| self.lib.add_file(f)).collect();
                    if let Some((album, cid)) = target {
                        if let Some(c) = self.lib.collections_mut(album).iter_mut().find(|c| c.id == cid) {
                            for id in &ids {
                                if !c.tracks.contains(id) {
                                    c.tracks.push(*id);
                                }
                            }
                        }
                    }
                    self.lib.save();
                    self.say(format!("Added {} files", ids.len()));
                }
            }
            Act::AddFolder => {
                if let Some(d) = platform::pick_folder() {
                    let n = self.lib.add_folder(&d);
                    self.lib.save();
                    self.say(format!("Added {n} tracks"));
                }
            }
            Act::NewCollection(album) => {
                let name = self.new_name.trim().to_string();
                if name.is_empty() {
                    return self.say("Give it a name first");
                }
                let artist = Some(self.new_artist.trim().to_string()).filter(|s| album && !s.is_empty());
                let id = self.lib.new_collection(album, name, artist);
                if album {
                    self.sel_album = Some(id)
                } else {
                    self.sel_playlist = Some(id)
                }
                self.new_name.clear();
                self.new_artist.clear();
                self.lib.save();
            }
            Act::Login => {
                if self.cfg.spotify_client_id.trim().is_empty() {
                    return self.say("Paste your Spotify Client ID first");
                }
                self.cfg.spotify_client_id = self.cfg.spotify_client_id.trim().to_string();
                self.cfg.save();
                self.sp.busy = true;
                spotify::login(self.cfg.spotify_client_id.clone(), self.tx.clone(), true);
            }
            Act::SetMode(m) => self.set_mode(m),
            Act::ThemePreset(i) => {
                if let Some(p) = skin::presets().get(i).cloned() {
                    self.theme = p;
                    self.theme_dirty = true;
                    self.fonts_dirty = true;
                    self.wall_dirty = true;
                }
            }
            Act::ThemeSave => {
                let mut t = self.theme.clone();
                if t.name.trim().is_empty() {
                    t.name = "My theme".into();
                }
                if self.embed_bg {
                    t.embed_bg();
                }
                let file: String = t.name.chars().map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' || c == '_' { c } else { '_' }).collect();
                let path = skin::themes_dir().join(format!("{file}.gat"));
                match t.save(&path) {
                    Ok(_) => {
                        self.saved_themes = skin::list_saved();
                        self.say(format!("Saved theme “{}”", t.name));
                    }
                    Err(e) => self.say(format!("Save failed: {e}")),
                }
            }
            Act::ThemeLoad(p) => self.load_theme_file(&p),
            Act::ThemeImport => match platform::pick_file("GlassAmp theme", &["gat"]) {
                Some(p) => self.load_theme_file(&p),
                None if platform::ANDROID => self.say("Put the .gat in the themes folder and use Load"),
                None => {}
            },
            Act::ThemeExport => {
                if let Some(p) = platform::save_file(&format!("{}.gat", self.theme.name), "GlassAmp theme", &["gat"]) {
                    let mut t = self.theme.clone();
                    if self.embed_bg {
                        t.embed_bg();
                    }
                    match t.save(&p) {
                        Ok(_) => self.say("Theme exported"),
                        Err(e) => self.say(format!("Export failed: {e}")),
                    }
                }
            }
            Act::ThemeDelete(p) => {
                let _ = std::fs::remove_file(p);
                self.saved_themes = skin::list_saved();
            }
            Act::PickFont(title) => {
                if let Some(p) = platform::pick_file("Font", &["ttf", "otf"]) {
                    let v = Some(p.to_string_lossy().to_string());
                    if title {
                        self.theme.title_font_path = v
                    } else {
                        self.theme.font_path = v
                    }
                    self.fonts_dirty = true;
                    self.theme_dirty = true;
                }
            }
            Act::PickBg => {
                if let Some(p) = platform::pick_file("Image", &["png", "jpg", "jpeg", "webp", "bmp", "gif"]) {
                    self.theme.bg_image.path = Some(p.to_string_lossy().to_string());
                    self.theme.bg_image.embedded = None;
                    self.wall_dirty = true;
                    self.theme_dirty = true;
                }
            }
            Act::OpenUrl(url) => {
                if platform::ANDROID {
                    ctx.copy_text(url);
                    self.say("Link copied to the clipboard");
                } else {
                    platform::open_url(&url);
                }
            }
            Act::EqPreset(i) => {
                if let Some(p) = self.eq_builtin.get(i).cloned() {
                    self.eq.apply(&p);
                    self.eq_dirty = true;
                }
            }
            Act::EqLoadSaved(path) => match EqPreset::load(&path) {
                Ok(p) => {
                    self.eq.apply(&p);
                    self.eq_dirty = true;
                    self.say(format!("Loaded preset “{}”", p.name));
                }
                Err(e) => self.say(e),
            },
            Act::EqSave => {
                let name = self.eq_name.trim().to_string();
                if name.is_empty() {
                    return self.say("Name your preset first");
                }
                let file: String = name.chars().map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' || c == '_' { c } else { '_' }).collect();
                let path = eq::eq_dir().join(format!("{file}.gaeq"));
                match self.eq.to_preset(&name).save(&path) {
                    Ok(_) => {
                        self.eq.name = name.clone();
                        self.saved_eq = eq::list_saved();
                        self.eq_dirty = true;
                        self.say(format!("Saved preset “{name}”"));
                    }
                    Err(e) => self.say(format!("Save failed: {e}")),
                }
            }
            Act::EqImport => match platform::pick_file("GlassAmp equalizer (.gaeq)", &["gaeq"]) {
                Some(p) => match EqPreset::load(&p) {
                    Ok(pr) => {
                        // keep a copy in the presets folder so it shows up in the list
                        let _ = pr.save(&eq::eq_dir().join(format!("{}.gaeq", pr.name)));
                        self.eq.apply(&pr);
                        self.saved_eq = eq::list_saved();
                        self.eq_dirty = true;
                        self.say(format!("Imported “{}”", pr.name));
                    }
                    Err(e) => self.say(e),
                },
                None if platform::ANDROID => self.say("Put the .gaeq in the eq folder and pick it from the list"),
                None => {}
            },
            Act::EqExport => {
                let name = if self.eq.name.trim().is_empty() { "My EQ".to_string() } else { self.eq.name.clone() };
                if let Some(p) = platform::save_file(&format!("{name}.gaeq"), "GlassAmp equalizer (.gaeq)", &["gaeq"]) {
                    match self.eq.to_preset(&name).save(&p) {
                        Ok(_) => self.say("Preset exported"),
                        Err(e) => self.say(format!("Export failed: {e}")),
                    }
                }
            }
            Act::EqDelete(path) => {
                let _ = std::fs::remove_file(path);
                self.saved_eq = eq::list_saved();
            }
            Act::CiderPlayUrl(url) => {
                if url.trim().is_empty() {
                    return self.say("Paste an Apple Music link first");
                }
                cider::call(&self.tx, &self.cider.settings, "/play-url".into(), Some(json!({ "url": url.trim() })));
                self.set_mode(Mode::Cider);
            }
            Act::CiderPlayItem(id, kind) => {
                cider::call(&self.tx, &self.cider.settings, "/play-item".into(), Some(cider::play_item_body(&id, &kind)));
            }
            Act::ToggleMini => self.set_mini(ctx, !self.mini),
            Act::TogglePin => {
                self.cfg.mini_on_top = !self.cfg.mini_on_top;
                self.cfg.save();
                if self.mini {
                    let lvl = if self.cfg.mini_on_top { egui::viewport::WindowLevel::AlwaysOnTop } else { egui::viewport::WindowLevel::Normal };
                    ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(lvl));
                }
            }
            Act::EqReset => {
                if let Some(p) = self.eq_builtin.first().cloned() {
                    self.eq.apply(&p);
                    self.eq_dirty = true;
                }
            }
            Act::ClearBg => {
                self.theme.bg_image.path = None;
                self.theme.bg_image.embedded = None;
                self.wall_dirty = true;
                self.theme_dirty = true;
            }
        }
    }

    pub fn apply_edit(&mut self, e: EditState) {
        let ed = meta::Edit {
            title: e.title.clone(),
            artist: e.artist.clone(),
            album: e.album.clone(),
            genre: e.genre.clone(),
            year: e.year.trim().parse().ok(),
            track: e.track.trim().parse().ok(),
        };
        let Some(path) = self.lib.get(e.id).map(|t| t.path.clone()) else { return };
        let res = meta::write(&path, &ed);
        let opt = |s: &str| Some(s.trim().to_string()).filter(|s| !s.is_empty());
        if let Some(t) = self.lib.get_mut(e.id) {
            t.title = opt(&ed.title);
            t.artist = opt(&ed.artist);
            t.album = opt(&ed.album);
            t.genre = opt(&ed.genre);
            t.year = ed.year;
            t.track_no = ed.track;
            if res.is_ok() {
                t.stamp = crate::model::file_stamp(&path);
            }
        }
        self.lib.save();
        match res {
            Ok(_) => self.say("Metadata saved to the file"),
            Err(m) => self.say(format!("Saved in library only ({m})")),
        }
    }
}

impl eframe::App for App {
    /// Runs once before every `ui` call: polling, theme refresh, backdrop upload, presence.
    fn logic(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.frame_no += 1;
        if self.frame_no == 3 && !self.startup_files.is_empty() {
            self.open_startup_files(ctx);
        }
        self.cider.queue_wanted.store(self.page == Page::Cider, Ordering::Relaxed);
        self.compact = ctx.content_rect().width() < 760.0;
        self.pump(ctx);
        if self.theme_dirty {
            self.refresh_theme(ctx);
        }
        if self.backdrop_dirty && self.backdrop_at.elapsed() > Duration::from_millis(140) {
            self.rebuild_backdrop(ctx);
        }
        let name = self.brand();
        if name != self.last_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(name.clone()));
            self.last_title = name;
        }
        self.sync_presence();
        #[cfg(target_os = "linux")]
        self.sync_mpris(ctx);
        self.update_viz(ctx);
        if self.eq_dirty {
            self.push_eq();
            self.eq_dirty = false;
            self.eq_changed_at = Some(Instant::now());
        }
        if let Some(at) = self.eq_changed_at {
            if at.elapsed() > Duration::from_millis(800) {
                self.eq.save();
                self.eq_changed_at = None;
            }
        }
        if let Some(at) = self.theme_changed_at {
            if at.elapsed() > Duration::from_millis(1200) {
                self.save_current_theme();
                self.theme_changed_at = None;
            }
        }
        // visualizer at its chosen frame rate, MIDI roll at ~60 fps, ~30 fps otherwise
        let ms = if self.viz_wanted() {
            1000.0 / self.cfg.viz_fps.clamp(24, 120) as f64
        } else if self.score.is_some() && self.page == Page::Now && !self.mini {
            1000.0 / 60.0
        } else {
            1000.0 / 30.0
        };
        ctx.request_repaint_after(Duration::from_micros((ms * 1000.0) as u64));
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let r = ui.max_rect();
        egui_glass::show_backdrop(ui, r);
        let mut acts: Vec<Act> = vec![];
        if self.mini {
            self.mini_ui(ui, &mut acts);
        } else {
            self.titlebar(ui, &mut acts);
            self.player_bar(ui, &mut acts);
            self.nav_rail(ui);
            self.central(ui, &mut acts);
        }
        self.overlays(&ctx, &mut acts);
        self.resize_grips(ui);
        for a in acts {
            self.apply(&ctx, a);
        }
    }

    fn on_exit(&mut self) {
        self.cfg.save();
        self.lib.save();
        self.save_current_theme();
        self.eq.save();
        if let Some(p) = self.dc.take() {
            p.clear();
            std::thread::sleep(Duration::from_millis(250));
        }
    }
}
