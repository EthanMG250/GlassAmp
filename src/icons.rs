//! Every icon is its own PNG in assets/icons (white on transparent) and is tinted at draw time,
//! so nothing depends on a font having the right glyphs.
use egui::{pos2, vec2, Color32, ColorImage, Context, Painter, Pos2, Rect, TextureHandle, TextureOptions};
use std::collections::HashMap;

macro_rules! icons {
    ($($name:ident => $file:literal),* $(,)?) => {
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        pub enum Ic { $($name),* }
        const ALL: &[(Ic, &[u8])] = &[ $( (Ic::$name, include_bytes!(concat!("../assets/icons/", $file, ".png"))) ),* ];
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

/// The PNGs are 128 px and drawn at 14 to 24 px, so they need mipmaps to stay crisp instead of thin and jagged.
const ICON_TEX: TextureOptions = TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..TextureOptions::LINEAR };

pub struct Icons {
    tex: HashMap<Ic, TextureHandle>,
}

impl Icons {
    pub fn load(ctx: &Context) -> Self {
        let mut tex = HashMap::new();
        for (ic, bytes) in ALL {
            if let Ok(img) = image::load_from_memory(bytes) {
                let img = img.to_rgba8();
                let ci = ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
                tex.insert(*ic, ctx.load_texture(format!("icon_{ic:?}"), ci, ICON_TEX));
            }
        }
        Self { tex }
    }
    pub fn paint(&self, p: &Painter, ic: Ic, center: Pos2, size: f32, tint: Color32) {
        if let Some(t) = self.tex.get(&ic) {
            let r = Rect::from_center_size(center, vec2(size, size));
            p.image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint);
        }
    }
}
