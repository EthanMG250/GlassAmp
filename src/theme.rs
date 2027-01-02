//! Turns a `skin::Theme` into runtime colours (Material 3 roles), configures egui, maps the
//! material onto `egui_glass::GlassStyle`, and paints the backdrop the glass refracts.
use crate::skin::{Fit, Rgba, Theme};
use egui::{ColorImage, Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Stroke, Ui, Visuals};
use egui_glass::{Glass, GlassStyle};
use image::{imageops, imageops::FilterType, RgbaImage};
use std::sync::Arc;

pub fn col(c: Rgba) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])
}
pub fn cr(v: f32) -> CornerRadius {
    CornerRadius::same(v.round().clamp(0.0, 255.0) as u8)
}

#[derive(Clone, Copy)]
pub struct Scheme {
    pub glass: bool,
    pub light: bool,
    pub primary: Color32,
    pub on_primary: Color32,
    pub container: Color32,
    pub on_container: Color32,
    pub secondary_container: Color32,
    pub on_secondary_container: Color32,
    pub on_surface: Color32,
    pub on_surface_var: Color32,
    pub ink: [u8; 3],
    pub radius: f32,
    pub solid: Color32,
    pub bg: Rgba,
    pub player_h: f32,
    pub nav_w: f32,
    pub tint: Rgba,
    pub blur: f32,
    pub refraction: f32,
    pub edge: f32,
    pub chromatic: f32,
    pub brightness: f32,
    pub saturation: f32,
    pub specular: f32,
    pub border: f32,
    pub shadow: f32,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    /// big sheets: content pages
    Panel,
    /// cards and dialogs
    #[allow(dead_code)]
    Card,
    /// the floating player (stronger lens)
    Bar,
    /// the nav rail (clear liquid glass)
    Rail,
}

impl Scheme {
    pub fn build(t: &Theme, cover_hue: Option<f32>) -> Self {
        let hue = if t.accent_from_cover { cover_hue.unwrap_or(t.accent_hue) } else { t.accent_hue };
        let (p, op, c, oc, sc, osc) = if t.light {
            (hsl(hue, 0.65, 0.40), hsl(hue, 0.2, 0.98), hsl(hue, 0.9, 0.90), hsl(hue, 0.6, 0.15), hsl(hue, 0.3, 0.88), hsl(hue, 0.4, 0.15))
        } else {
            (hsl(hue, 0.85, 0.80), hsl(hue, 0.6, 0.20), hsl(hue, 0.45, 0.32), hsl(hue, 0.9, 0.90), hsl(hue, 0.2, 0.30), hsl(hue, 0.35, 0.90))
        };
        let o = |v: Option<Rgba>, d: Color32| v.map(col).unwrap_or(d);
        Self {
            glass: t.glass,
            light: t.light,
            primary: o(t.primary, p),
            on_primary: o(t.on_primary, op),
            container: o(t.container, c),
            on_container: o(t.on_container, oc),
            secondary_container: o(t.secondary_container, sc),
            on_secondary_container: o(t.on_secondary_container, osc),
            on_surface: col(t.text),
            on_surface_var: col(t.text_dim),
            ink: [t.ink[0], t.ink[1], t.ink[2]],
            radius: t.radius_scale,
            solid: col(t.solid),
            bg: t.bg,
            player_h: t.player_h,
            nav_w: t.nav_w,
            tint: t.glass_tint,
            blur: t.glass_blur,
            refraction: t.glass_refraction,
            edge: t.glass_edge,
            chromatic: t.glass_chromatic,
            brightness: t.glass_brightness,
            saturation: t.glass_saturation,
            specular: t.specular,
            border: t.glass_border,
            shadow: t.glass_shadow,
        }
    }
    /// Overlay colour for hover states (white on dark themes, black on light ones).
    pub fn ink(&self, a: u8) -> Color32 {
        Color32::from_rgba_unmultiplied(self.ink[0], self.ink[1], self.ink[2], a)
    }
    pub fn r(&self, v: f32) -> f32 {
        v * self.radius
    }
    pub fn cr(&self, v: f32) -> CornerRadius {
        cr(self.r(v))
    }
    pub fn glass_style(&self, kind: Kind, radius: f32) -> GlassStyle {
        let (blur_k, refr_k, edge_k, base) = match kind {
            Kind::Panel => (1.5, 0.35, 1.0, GlassStyle::panel()),
            Kind::Card => (1.0, 1.0, 1.0, GlassStyle::regular()),
            Kind::Bar => (0.7, 1.35, 1.4, GlassStyle::clear()),
            // the nav rail: clear glass that bends what's behind it, with a bright rim
            Kind::Rail => (0.55, 1.6, 1.7, GlassStyle::clear()),
        };
        GlassStyle {
            corner_radius: self.r(radius),
            blur: self.blur * blur_k,
            refraction: self.refraction * refr_k,
            edge_width: self.edge * edge_k,
            chromatic: self.chromatic,
            tint: col(self.tint),
            brightness: self.brightness,
            saturation: self.saturation,
            specular: self.specular,
            border: self.border,
            shadow: self.shadow,
            ..base
        }
    }
}

/// A surface: real liquid glass when enabled, otherwise a flat Material panel ("Amp" look).
pub fn surface<R>(ui: &mut Ui, s: &Scheme, kind: Kind, radius: f32, margin: i8, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    let text = s.on_surface;
    let body = move |ui: &mut Ui| {
        ui.visuals_mut().override_text_color = Some(text);
        add(ui)
    };
    if s.glass {
        Glass::new(s.glass_style(kind, radius)).inner_margin(Margin::same(margin)).show(ui, body)
    } else {
        egui::Frame::new()
            .fill(s.solid)
            .corner_radius(s.cr(radius))
            .stroke(Stroke::new(1.0_f32, s.ink(22)))
            .inner_margin(Margin::same(margin))
            .show(ui, body)
    }
}

pub fn hsl(h: f32, s: f32, l: f32) -> Color32 {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = h.rem_euclid(360.0) / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r, g, b) = match hp as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    Color32::from_rgb(((r + m) * 255.0) as u8, ((g + m) * 255.0) as u8, ((b + m) * 255.0) as u8)
}

/// The cover's main colour, as a hue: a histogram of the vivid pixels' hues, weighted by how vivid each
/// one is. (Averaging every pixel turned most covers grey, so the accent never followed them.)
/// `None` for covers with almost no colour, like black-and-white ones.
pub fn dominant_hue(img: &image::RgbaImage) -> Option<f32> {
    let mut bins = [0f32; 36];
    let mut total = 0f32;
    let mut n = 0u32;
    for px in img.pixels().step_by(3) {
        n += 1;
        let (r, g, b) = (px[0] as f32 / 255.0, px[1] as f32 / 255.0, px[2] as f32 / 255.0);
        let mx = r.max(g).max(b);
        let mn = r.min(g).min(b);
        let sat = if mx > 0.0 { (mx - mn) / mx } else { 0.0 };
        if sat < 0.25 || mx < 0.2 {
            continue;
        }
        let Some(h) = hue_of(px[0], px[1], px[2]) else { continue };
        let w = sat * mx;
        bins[((h / 10.0) as usize).min(35)] += w;
        total += w;
    }
    // at least a few percent of the picture has to be coloured
    if n == 0 || total < n as f32 * 0.03 {
        return None;
    }
    // the strongest bin, with its neighbours, so a hue split across two bins still wins
    let score = |i: usize| bins[(i + 35) % 36] * 0.5 + bins[i] + bins[(i + 1) % 36] * 0.5;
    let best = (0..36).max_by(|&a, &b| score(a).total_cmp(&score(b)))?;
    // weighted mean hue inside the winning window
    let (mut x, mut y) = (0f32, 0f32);
    for (k, wk) in [((best + 35) % 36, 0.5), (best, 1.0), ((best + 1) % 36, 0.5)] {
        let a = (k as f32 * 10.0 + 5.0).to_radians();
        x += a.cos() * bins[k] * wk;
        y += a.sin() * bins[k] * wk;
    }
    Some(y.atan2(x).to_degrees().rem_euclid(360.0))
}

pub fn hue_of(r: u8, g: u8, b: u8) -> Option<f32> {
    let (r, g, b) = (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
    let mx = r.max(g).max(b);
    let mn = r.min(g).min(b);
    let d = mx - mn;
    if d < 0.1 || mx < 0.15 {
        return None;
    }
    let h = if mx == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if mx == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    Some(h * 60.0)
}

// ------------------------------------------------------------------ fonts
fn valid_font(bytes: &[u8]) -> bool {
    ab_glyph::FontRef::try_from_slice(bytes).is_ok()
}

/// Asks fontconfig for a UI font: the first of Segoe UI, Inter or SF Pro Text that is really installed
/// (fc-match substitutes silently, so the family it returns is checked), else whatever "sans-serif" is.
#[cfg(target_os = "linux")]
fn linux_ui_font() -> Option<(String, u32)> {
    let ask = |pattern: &str| -> Option<(String, String, u32)> {
        let out = std::process::Command::new("fc-match").args(["-f", "%{family}\n%{file}\n%{index}", pattern]).output().ok()?;
        let txt = String::from_utf8_lossy(&out.stdout).into_owned();
        let mut it = txt.lines();
        let family = it.next()?.to_string();
        let file = it.next()?.to_string();
        // fontconfig puts a variable font's named instance in the high 16 bits; the face is the low 16
        let index = it.next().and_then(|i| i.trim().parse::<u32>().ok()).unwrap_or(0) & 0xFFFF;
        (!file.is_empty()).then_some((family, file, index))
    };
    for want in ["Segoe UI", "Inter", "SF Pro Text"] {
        if let Some((fam, file, idx)) = ask(&format!("{want}:style=Regular")) {
            if fam.split(',').any(|f| f.trim().eq_ignore_ascii_case(want)) {
                return Some((file, idx));
            }
        }
    }
    ask("sans-serif:style=Regular").map(|(_, f, i)| (f, i))
}

pub fn install_fonts(ctx: &Context, ui_font: &Option<String>, title_font: &Option<String>) {
    let mut fonts = FontDefinitions::default();
    let add = |fonts: &mut FontDefinitions, key: &str, path: &str, front: bool| -> bool {
        match std::fs::read(path) {
            Ok(bytes) if valid_font(&bytes) => {
                fonts.font_data.insert(key.into(), Arc::new(FontData::from_owned(bytes)));
                let fam = fonts.families.entry(FontFamily::Proportional).or_default();
                if front {
                    fam.insert(0, key.into());
                } else {
                    fam.push(key.into());
                }
                true
            }
            _ => false,
        }
    };
    if cfg!(windows) {
        add(&mut fonts, "segoeui", "C:\\Windows\\Fonts\\segoeui.ttf", true);
        for (k, p) in [("msyh", "C:\\Windows\\Fonts\\msyh.ttc"), ("malgun", "C:\\Windows\\Fonts\\malgun.ttf")] {
            add(&mut fonts, k, p, false);
        }
    } else {
        // Linux: the closest thing to Segoe UI that is installed (Segoe UI itself, Inter, SF Pro), else the
        // desktop's own sans-serif, found with fontconfig. egui's bundled Ubuntu Light stays as the last fallback.
        #[cfg(target_os = "linux")]
        if let Some((path, index)) = linux_ui_font() {
            if let Ok(bytes) = std::fs::read(&path) {
                if ab_glyph::FontRef::try_from_slice_and_index(&bytes, index).is_ok() {
                    let mut fd = FontData::from_owned(bytes);
                    fd.index = index;
                    fonts.font_data.insert("system_ui".into(), Arc::new(fd));
                    fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "system_ui".into());
                }
            }
        }
        for (k, p) in [
            ("droid", "/system/fonts/DroidSansFallback.ttf"),
            ("noto", "/usr/share/fonts/noto/NotoSans-Regular.ttf"),
            ("dejavu", "/usr/share/fonts/TTF/DejaVuSans.ttf"),
            ("notocjk", "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc"),
        ] {
            add(&mut fonts, k, p, false);
        }
    }
    if let Some(p) = ui_font {
        add(&mut fonts, "user_ui", p, true);
    }
    // the "title" family always exists (egui panics on unknown families)
    let mut title: Vec<String> = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    if let Some(p) = title_font {
        if let Ok(bytes) = std::fs::read(p) {
            if valid_font(&bytes) {
                fonts.font_data.insert("user_title".into(), Arc::new(FontData::from_owned(bytes)));
                title.insert(0, "user_title".into());
            }
        }
    }
    fonts.families.insert(FontFamily::Name("title".into()), title);
    ctx.set_fonts(fonts);
}

pub fn title_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("title".into()))
}

pub fn apply(ctx: &Context, s: &Scheme) {
    let mut v = if s.light { Visuals::light() } else { Visuals::dark() };
    v.panel_fill = Color32::TRANSPARENT;
    v.window_fill = if s.glass {
        if s.light { Color32::from_rgba_unmultiplied(250, 248, 252, 245) } else { Color32::from_rgba_unmultiplied(30, 28, 42, 245) }
    } else {
        s.solid
    };
    v.window_corner_radius = s.cr(24.0);
    v.window_stroke = Stroke::new(1.0_f32, s.ink(40));
    v.override_text_color = Some(s.on_surface);
    // smooth outline rendering: no hinting (it snaps glyph outlines to the pixel grid, which looked blocky),
    // and a milder coverage curve than egui's dark-mode default, which thickened the edges
    v.text_options.font_hinting = false;
    v.text_options.color_transfer_function =
        if s.light { egui::epaint::FontColorTransferFunction::Off } else { egui::epaint::FontColorTransferFunction::Gamma(0.8) };
    // text fields: a soft glass well, not egui's solid black/white box
    v.text_edit_bg_color = Some(s.ink(22));
    v.extreme_bg_color = s.ink(30);
    v.selection.bg_fill = s.container;
    v.selection.stroke = Stroke::new(1.0_f32, s.primary);
    let r = s.cr(14.0);
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = r;
    }
    v.widgets.noninteractive.bg_fill = Color32::TRANSPARENT;
    v.widgets.inactive.bg_fill = s.ink(18);
    v.widgets.inactive.weak_bg_fill = s.ink(18);
    v.widgets.hovered.bg_fill = s.ink(36);
    v.widgets.hovered.weak_bg_fill = s.ink(36);
    v.widgets.active.bg_fill = s.container;
    v.widgets.active.weak_bg_fill = s.container;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, s.ink(26));
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, s.ink(60));
    ctx.set_theme(if s.light { egui::Theme::Light } else { egui::Theme::Dark });
    ctx.all_styles_mut(|st| {
        st.visuals = v.clone();
        st.spacing.item_spacing = egui::vec2(10.0, 10.0);
        st.spacing.button_padding = egui::vec2(16.0, 8.0);
    });
}

// --------------------------------------------------------------- backdrop
const BW: u32 = 640;
const BH: u32 = 360;

fn fill_to(img: &RgbaImage, fit: Fit) -> RgbaImage {
    // returns a BW x BH canvas; transparent where the image doesn't reach
    let (w, h) = (img.width() as f32, img.height() as f32);
    let (cw, ch) = (BW as f32, BH as f32);
    let mut out = RgbaImage::new(BW, BH);
    match fit {
        Fit::Stretch => imageops::overlay(&mut out, &imageops::resize(img, BW, BH, FilterType::Triangle), 0, 0),
        Fit::Cover => {
            let k = (cw / w).max(ch / h);
            let rs = imageops::resize(img, (w * k).ceil() as u32, (h * k).ceil() as u32, FilterType::Triangle);
            let x = (rs.width().saturating_sub(BW)) / 2;
            let y = (rs.height().saturating_sub(BH)) / 2;
            let part = imageops::crop_imm(&rs, x, y, BW.min(rs.width()), BH.min(rs.height())).to_image();
            imageops::overlay(&mut out, &part, 0, 0);
        }
        Fit::Contain => {
            let k = (cw / w).min(ch / h);
            let rs = imageops::resize(img, (w * k).max(1.0) as u32, (h * k).max(1.0) as u32, FilterType::Triangle);
            let x = ((BW - rs.width().min(BW)) / 2) as i64;
            let y = ((BH - rs.height().min(BH)) / 2) as i64;
            imageops::overlay(&mut out, &rs, x, y);
        }
    }
    out
}

fn blur_fast(img: &RgbaImage, sigma: f32) -> RgbaImage {
    if sigma < 0.4 {
        return img.clone();
    }
    let (w, h) = (img.width() / 4, img.height() / 4);
    let small = imageops::resize(img, w.max(1), h.max(1), FilterType::Triangle);
    let blurred = imageops::blur(&small, (sigma / 4.0).max(0.3));
    imageops::resize(&blurred, img.width(), img.height(), FilterType::Triangle)
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// The picture every glass surface refracts: base colour + colour glows + (blurred cover art |
/// your wallpaper). Flat ("Amp") mode gets only the base colour and the wallpaper, if any.
pub fn compose_backdrop(t: &Theme, s: &Scheme, cover: Option<&RgbaImage>, wall: Option<&RgbaImage>) -> ColorImage {
    let base = [t.bg[0] as f32, t.bg[1] as f32, t.bg[2] as f32];
    let top = mix(base, [255.0, 255.0, 255.0], if t.light { 0.0 } else { 0.05 });
    let mut px = vec![0f32; (BW * BH * 3) as usize];
    let glow_k = if t.glass { t.glow } else { 0.0 };
    let (c1, c2) = (s.container, s.primary);
    for y in 0..BH {
        for x in 0..BW {
            let (u, v) = (x as f32 / BW as f32, y as f32 / BH as f32);
            let mut c = mix(top, base, v);
            if glow_k > 0.0 {
                for (cx, cy, rad, color, a) in [(0.18, 0.28, 0.55, c1, 0.75), (0.84, 0.80, 0.50, c2, 0.45), (0.62, 0.12, 0.35, c2, 0.25)] {
                    let d = (((u - cx) * 16.0 / 9.0).powi(2) + (v - cy).powi(2)).sqrt() / rad;
                    let g = (1.0 - d).clamp(0.0, 1.0);
                    c = mix(c, [color.r() as f32, color.g() as f32, color.b() as f32], g * g * a * glow_k.min(2.0) * 0.8);
                }
            }
            let i = ((y * BW + x) * 3) as usize;
            px[i..i + 3].copy_from_slice(&c);
        }
    }
    let mut layer = |img: &RgbaImage, opacity: f32, saturate: f32, dim: Option<Rgba>| {
        for y in 0..BH {
            for x in 0..BW {
                let p = img.get_pixel(x, y).0;
                let a = p[3] as f32 / 255.0 * opacity;
                if a <= 0.0 {
                    continue;
                }
                let mut c = [p[0] as f32, p[1] as f32, p[2] as f32];
                let lum = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
                c = mix([lum; 3], c, saturate);
                if let Some(d) = dim {
                    c = mix(c, [d[0] as f32, d[1] as f32, d[2] as f32], d[3] as f32 / 255.0);
                }
                let i = ((y * BW + x) * 3) as usize;
                let cur = [px[i], px[i + 1], px[i + 2]];
                px[i..i + 3].copy_from_slice(&mix(cur, c, a));
            }
        }
    };
    if let Some(w) = wall {
        layer(&blur_fast(&fill_to(w, t.bg_image.fit), t.bg_image.blur), t.bg_image.opacity, 1.0, Some(t.bg_image.dim));
    } else if let (true, true, Some(c)) = (t.glass, t.cover_backdrop, cover) {
        layer(&blur_fast(&fill_to(c, Fit::Cover), 26.0), t.cover_backdrop_strength.clamp(0.0, 1.0), 1.35, Some([t.bg[0], t.bg[1], t.bg[2], 70]));
    }
    let mut raw = Vec::with_capacity((BW * BH * 4) as usize);
    for i in 0..(BW * BH) as usize {
        raw.extend_from_slice(&[px[i * 3].clamp(0.0, 255.0) as u8, px[i * 3 + 1].clamp(0.0, 255.0) as u8, px[i * 3 + 2].clamp(0.0, 255.0) as u8, 255]);
    }
    ColorImage::from_rgba_unmultiplied([BW as usize, BH as usize], &raw)
}
