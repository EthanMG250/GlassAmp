//! Every icon is a vector (assets/icons-svg, white on transparent). Each one is rendered with resvg at the exact
//! number of screen pixels it is drawn at, then tinted at draw time, so icons stay sharp at any size and UI
//! scale, and nothing depends on a font having the right glyphs.
use egui::{pos2, vec2, Color32, ColorImage, Context, Painter, Pos2, Rect, TextureHandle, TextureOptions};
use std::collections::HashMap;
use std::sync::Mutex;

macro_rules! icons {
    ($($name:ident => $file:literal),* $(,)?) => {
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        pub enum Ic { $($name),* }
        const ALL: &[(Ic, &str, &[u8])] = &[ $( (Ic::$name, $file, include_bytes!(concat!("../assets/icons-svg/", $file, ".svg"))) ),* ];
    };
}

icons! {
    Close => "close", Minimize => "minimize", Maximize => "maximize", Restore => "restore",
    Play => "play", Pause => "pause", Prev => "prev", Next => "next",
    Shuffle => "shuffle", Repeat => "repeat", RepeatOne => "repeat_one", Volume => "volume",
    More => "more", Search => "search", Plus => "plus", Minus => "minus", Folder => "folder",
    Edit => "edit", Trash => "trash", Import => "import", Export => "export",
    Now => "now", Songs => "songs", Playlist => "playlist", Album => "album",
    Spotify => "spotify", Theme => "theme", Settings => "settings", Piano => "piano",
    Heart => "heart", Link => "link", Eq => "eq", Cider => "cider", Mini => "mini", Expand => "expand", Pin => "pin",
}

fn render(tree: &resvg::usvg::Tree, px: u32) -> Option<resvg::tiny_skia::Pixmap> {
    let mut pm = resvg::tiny_skia::Pixmap::new(px, px)?;
    let sz = tree.size();
    let k = px as f32 / sz.width().max(sz.height());
    resvg::render(tree, resvg::tiny_skia::Transform::from_scale(k, k), &mut pm.as_mut());
    Some(pm)
}

pub struct Icons {
    trees: HashMap<Ic, resvg::usvg::Tree>,
    /// rendered icons, by icon and size in physical pixels
    cache: Mutex<HashMap<(Ic, u32), TextureHandle>>,
}

impl Icons {
    pub fn load(_ctx: &Context) -> Self {
        let opt = resvg::usvg::Options::default();
        let trees = ALL.iter().filter_map(|(ic, _, bytes)| resvg::usvg::Tree::from_data(bytes, &opt, &resvg::usvg::Resolvers::default()).ok().map(|t| (*ic, t))).collect();
        Self { trees, cache: Mutex::new(HashMap::new()) }
    }

    /// The icon rendered at `px` physical pixels square (made once per size, then reused).
    fn texture(&self, ctx: &Context, ic: Ic, px: u32) -> Option<TextureHandle> {
        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(t) = cache.get(&(ic, px)) {
            return Some(t.clone());
        }
        let pm = render(self.trees.get(&ic)?, px)?;
        let img = ColorImage::from_rgba_premultiplied([px as usize, px as usize], pm.data());
        let t = ctx.load_texture(format!("icon_{ic:?}_{px}"), img, TextureOptions::LINEAR);
        cache.insert((ic, px), t.clone());
        Some(t)
    }

    pub fn paint(&self, p: &Painter, ic: Ic, center: Pos2, size: f32, tint: Color32) {
        let ppp = p.ctx().pixels_per_point();
        let px = (size * ppp).round().clamp(4.0, 1024.0) as u32;
        let Some(t) = self.texture(p.ctx(), ic, px) else { return };
        // on whole physical pixels, so the 1:1 rendering is not resampled
        let side = px as f32 / ppp;
        let min = pos2(((center.x - side / 2.0) * ppp).round() / ppp, ((center.y - side / 2.0) * ppp).round() / ppp);
        p.image(t.id(), Rect::from_min_size(min, vec2(side, side)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every vector icon parses and draws something at the sizes the UI uses.
    #[test]
    fn vector_icons_render() {
        let opt = resvg::usvg::Options::default();
        for (ic, _, bytes) in ALL {
            let tree = resvg::usvg::Tree::from_data(bytes, &opt, &resvg::usvg::Resolvers::default()).unwrap_or_else(|e| panic!("{ic:?}: {e}"));
            for px in [14, 22, 54] {
                let pm = render(&tree, px).unwrap();
                let ink: u32 = pm.data().chunks(4).map(|p| p[3] as u32).sum();
                assert!(ink > 255 * px / 2, "{ic:?} at {px} px is almost empty");
            }
        }
    }

    /// The traced vectors cover the same pixels as the PNGs they came from (set ICON_PNG_DIR to check).
    #[test]
    fn vector_icons_match_pngs() {
        let Ok(dir) = std::env::var("ICON_PNG_DIR") else { return };
        let opt = resvg::usvg::Options::default();
        for (ic, file, bytes) in ALL {
            let Ok(png) = image::open(format!("{dir}/{file}.png")) else { continue };
            if *ic == Ic::Theme {
                continue; // redrawn taller, not traced
            }
            let png = png.to_rgba8();
            let pm = render(&resvg::usvg::Tree::from_data(bytes, &opt, &resvg::usvg::Resolvers::default()).unwrap(), 128).unwrap();
            let (mut both, mut any) = (0, 0);
            for (i, p) in png.pixels().enumerate() {
                let (a, b) = (p[3] > 127, pm.data()[i * 4 + 3] > 127);
                both += (a && b) as u32;
                any += (a || b) as u32;
            }
            let iou = both as f32 / any.max(1) as f32;
            assert!(iou > 0.93, "{file}: vector and PNG overlap only {iou:.3}");
        }
    }
}
