//! The complete look of the app. Serialised as `.gat` (GlassAmp Theme) = pretty JSON.
//! Old .gat files still load: unknown fields are ignored, missing ones take defaults.
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub type Rgba = [u8; 4];

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq)]
pub enum BtnStyle {
    Glyphs,
    Dots,
    Pills,
}
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq)]
pub enum Fit {
    Cover,
    Contain,
    Stretch,
}

#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct TitleBar {
    pub height: f32,
    pub bg: Rgba,
    pub text: Rgba,
    pub show_title: bool,
    pub custom_title: String,
    pub show_logo: bool,
    pub controls_left: bool,
    pub style: BtnStyle,
    pub btn_size: f32,
    pub btn_color: Rgba,
    pub min_color: Rgba,
    pub max_color: Rgba,
    pub close_color: Rgba,
    pub rounding: f32,
    pub line: bool,
}
impl Default for TitleBar {
    fn default() -> Self {
        Self {
            height: 48.0,
            bg: [0, 0, 0, 0],
            text: [235, 230, 240, 255],
            show_title: true,
            custom_title: String::new(),
            show_logo: true,
            controls_left: false,
            style: BtnStyle::Glyphs,
            btn_size: 15.0,
            btn_color: [235, 230, 240, 255],
            min_color: [255, 189, 68, 255],
            max_color: [0, 202, 78, 255],
            close_color: [232, 76, 76, 255],
            rounding: 0.0,
            line: false,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct BgImage {
    pub path: Option<String>,
    /// base64 of the image, so a .gat can be shared as a single file
    pub embedded: Option<String>,
    pub fit: Fit,
    pub opacity: f32,
    pub blur: f32,
    pub dim: Rgba,
}
impl Default for BgImage {
    fn default() -> Self {
        Self { path: None, embedded: None, fit: Fit::Cover, opacity: 1.0, blur: 0.0, dim: [0, 0, 0, 60] }
    }
}
impl BgImage {
    pub fn bytes(&self) -> Option<Vec<u8>> {
        if let Some(e) = &self.embedded {
            return B64.decode(e).ok();
        }
        self.path.as_ref().and_then(|p| fs::read(p).ok())
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct Theme {
    pub format: String,
    pub name: String,
    /// liquid glass ON => "GlassAmp", OFF => "Amp"
    pub glass: bool,
    pub light: bool,
    // text + overlay colours
    pub text: Rgba,
    pub text_dim: Rgba,
    pub ink: Rgba,
    // backdrop + flat surfaces
    pub bg: Rgba,
    pub solid: Rgba,
    // accent (Material 3 roles)
    pub accent_from_cover: bool,
    pub accent_hue: f32,
    pub primary: Option<Rgba>,
    pub on_primary: Option<Rgba>,
    pub container: Option<Rgba>,
    pub on_container: Option<Rgba>,
    pub secondary_container: Option<Rgba>,
    pub on_secondary_container: Option<Rgba>,
    // liquid glass material (egui_glass GlassStyle)
    pub glass_tint: Rgba,
    pub glass_blur: f32,
    pub glass_refraction: f32,
    pub glass_edge: f32,
    pub glass_chromatic: f32,
    pub glass_brightness: f32,
    pub glass_saturation: f32,
    pub specular: f32,
    pub glass_border: f32,
    pub glass_shadow: f32,
    // what the glass refracts
    pub glow: f32,
    pub cover_backdrop: bool,
    pub cover_backdrop_strength: f32,
    // shape / sizes / fonts
    pub radius_scale: f32,
    pub ui_scale: f32,
    pub font_path: Option<String>,
    pub title_font_path: Option<String>,
    pub tb: TitleBar,
    pub player_h: f32,
    pub nav_w: f32,
    pub bg_image: BgImage,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            format: "gat2".into(),
            name: "Liquid Glass".into(),
            glass: true,
            light: false,
            text: [238, 233, 243, 255],
            text_dim: [196, 190, 206, 255],
            ink: [255, 255, 255, 255],
            bg: [18, 16, 30, 255],
            solid: [38, 35, 48, 255],
            accent_from_cover: true,
            accent_hue: 265.0,
            primary: None,
            on_primary: None,
            container: None,
            on_container: None,
            secondary_container: None,
            on_secondary_container: None,
            glass_tint: [14, 12, 28, 70],
            glass_blur: 14.0,
            glass_refraction: 16.0,
            glass_edge: 14.0,
            glass_chromatic: 0.35,
            glass_brightness: 1.08,
            glass_saturation: 1.25,
            specular: 0.7,
            glass_border: 0.45,
            glass_shadow: 0.35,
            glow: 1.0,
            cover_backdrop: true,
            cover_backdrop_strength: 0.85,
            radius_scale: 1.0,
            ui_scale: 1.0,
            font_path: None,
            title_font_path: None,
            tb: TitleBar::default(),
            player_h: 112.0,
            nav_w: 96.0,
            bg_image: BgImage::default(),
        }
    }
}

pub fn presets() -> Vec<Theme> {
    let glass = Theme::default();
    let clear = Theme {
        name: "Clear Glass".into(),
        glass_tint: [255, 255, 255, 14],
        glass_blur: 3.0,
        glass_refraction: 30.0,
        glass_edge: 34.0,
        glass_chromatic: 0.5,
        glass_brightness: 1.02,
        glass_shadow: 0.25,
        ..Theme::default()
    };
    let frosted = Theme {
        name: "Frosted Light".into(),
        light: true,
        text: [28, 27, 34, 255],
        text_dim: [78, 74, 88, 255],
        ink: [0, 0, 0, 255],
        bg: [232, 226, 246, 255],
        glass_tint: [255, 255, 255, 110],
        glass_blur: 22.0,
        glass_refraction: 12.0,
        glass_brightness: 1.04,
        glass_saturation: 1.15,
        glass_border: 0.7,
        glass_shadow: 0.2,
        accent_from_cover: false,
        accent_hue: 262.0,
        tb: TitleBar { text: [28, 27, 34, 255], btn_color: [28, 27, 34, 255], ..TitleBar::default() },
        ..Theme::default()
    };
    let amp = Theme {
        name: "Amp (flat)".into(),
        glass: false,
        bg: [28, 27, 31, 255],
        solid: [43, 41, 48, 255],
        glow: 0.0,
        cover_backdrop: false,
        radius_scale: 0.75,
        accent_from_cover: false,
        ..Theme::default()
    };
    let mut sakura = Theme {
        name: "Sakura".into(),
        bg: [48, 12, 30, 255],
        glass_tint: [40, 8, 24, 70],
        accent_from_cover: false,
        accent_hue: 338.0,
        ..Theme::default()
    };
    sakura.tb.style = BtnStyle::Dots;
    sakura.tb.controls_left = true;
    let paper = Theme {
        name: "Paper (flat light)".into(),
        glass: false,
        light: true,
        text: [28, 27, 31, 255],
        text_dim: [73, 69, 79, 255],
        ink: [0, 0, 0, 255],
        bg: [254, 247, 255, 255],
        solid: [243, 237, 247, 255],
        glow: 0.0,
        cover_backdrop: false,
        accent_from_cover: false,
        accent_hue: 250.0,
        tb: TitleBar { text: [28, 27, 31, 255], btn_color: [28, 27, 31, 255], ..TitleBar::default() },
        ..Theme::default()
    };
    vec![glass, clear, frosted, amp, sakura, paper]
}

pub fn themes_dir() -> PathBuf {
    crate::platform::data_dir().join("themes")
}

pub fn list_saved() -> Vec<(String, PathBuf)> {
    let mut v: Vec<(String, PathBuf)> = fs::read_dir(themes_dir())
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.extension().map_or(false, |x| x == "gat"))
                .map(|p| (p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(), p))
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

impl Theme {
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(d) = path.parent() {
            fs::create_dir_all(d)?;
        }
        let s = serde_json::to_string_pretty(self).map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
        fs::write(path, s)
    }
    pub fn load(path: &Path) -> Result<Theme, String> {
        let s = fs::read_to_string(path).map_err(|e| e.to_string())?;
        serde_json::from_str(&s).map_err(|e| format!("not a valid .gat theme: {e}"))
    }
    /// Bake the background image into the theme so the file is self-contained.
    pub fn embed_bg(&mut self) {
        if let Some(p) = &self.bg_image.path {
            if let Ok(b) = fs::read(p) {
                self.bg_image.embedded = Some(B64.encode(b));
            }
        }
    }
}

pub fn system_fonts() -> Vec<(String, PathBuf)> {
    let mut roots: Vec<PathBuf> = vec![];
    if cfg!(windows) {
        roots.push(PathBuf::from("C:\\Windows\\Fonts"));
        if let Some(l) = dirs::data_local_dir() {
            roots.push(l.join("Microsoft\\Windows\\Fonts"));
        }
    } else {
        roots.push(PathBuf::from("/system/fonts"));
        roots.push(PathBuf::from("/usr/share/fonts"));
        roots.push(PathBuf::from("/usr/local/share/fonts"));
        if let Some(d) = dirs::data_dir() {
            roots.push(d.join("fonts"));
        }
        if let Some(h) = dirs::home_dir() {
            roots.push(h.join(".fonts"));
        }
    }
    let mut out = vec![];
    for r in roots {
        for e in walkdir::WalkDir::new(r).max_depth(4).into_iter().filter_map(|e| e.ok()) {
            let p = e.path();
            let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("").to_lowercase();
            if e.file_type().is_file() && matches!(ext.as_str(), "ttf" | "otf") {
                let n = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                out.push((n, p.to_path_buf()));
            }
        }
    }
    out.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
    out.dedup_by(|a, b| a.0 == b.0);
    out
}
