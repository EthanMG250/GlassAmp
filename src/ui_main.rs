//! Layout and pages. Surfaces are real liquid glass (egui_glass) or flat Material panels.
use crate::app::*;
use crate::icons::Ic;
use crate::midi::{is_black, note_name};
use crate::platform;
use crate::theme::{self, col, cr, hsl, Kind, Scheme};
use crate::widgets as w;
use egui::{
    pos2, vec2, Align, Align2, Color32, CornerRadius, FontId, Frame, Id, Layout, Margin, Panel, Rect, RichText,
    ScrollArea, Sense, Stroke, StrokeKind, TextEdit, Ui, UiBuilder, ViewportCommand,
};

pub fn fmt_time(s: f64) -> String {
    let s = s.max(0.0) as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

/// A sub-region with its own layout that doesn't move the parent's cursor.
pub(crate) fn region<R>(ui: &mut Ui, rect: Rect, layout: Layout, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.scope_builder(UiBuilder::new().max_rect(rect).layout(layout), add).inner
}

impl App {
    // ---------------------------------------------------------- title bar
    pub fn titlebar(&mut self, ui: &mut Ui, acts: &mut Vec<Act>) {
        if platform::ANDROID {
            return;
        }
        let s = self.scheme;
        let tb = self.theme.tb.clone();
        let brand = self.brand();
        let logo = self.logo.clone();
        let ctx = ui.ctx().clone();
        Panel::top("title").exact_size(tb.height.max(28.0)).show_separator_line(false).frame(Frame::NONE).show(ui, |ui| {
            let rect = ui.max_rect();
            if tb.bg[3] > 0 {
                let r = tb.rounding.round().clamp(0.0, 80.0) as u8;
                ui.painter().rect_filled(rect, CornerRadius { nw: r, ne: r, sw: 0, se: 0 }, col(tb.bg));
            }
            if tb.line {
                ui.painter().line_segment([rect.left_bottom(), rect.right_bottom()], Stroke::new(1.0_f32, s.ink(40)));
            }
            let drag = ui.interact(rect, Id::new("tb_drag"), Sense::click_and_drag());
            if drag.drag_started() {
                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
            }
            if drag.double_clicked() {
                let m = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                ctx.send_viewport_cmd(ViewportCommand::Maximized(!m));
            }
            ui.horizontal_centered(|ui| {
                if tb.controls_left {
                    ui.add_space(12.0);
                    self.window_controls(ui, &ctx, &tb, &s);
                    ui.add_space(14.0);
                } else {
                    ui.add_space(20.0);
                }
                if tb.show_logo {
                    if let Some(l) = &logo {
                        ui.add(egui::Image::new(egui::load::SizedTexture::new(l.id(), vec2(26.0, 26.0))));
                    }
                }
                if tb.show_title {
                    let text = if tb.custom_title.trim().is_empty() { brand.clone() } else { tb.custom_title.clone() };
                    ui.label(RichText::new(text).font(theme::title_font(17.0)).strong().color(col(tb.text)));
                }
                if w::icon_button(ui, &self.icons, &s, Ic::Mini, 28.0, None, col(tb.btn_color)).on_hover_text("Mini mode (Ctrl+M)").clicked() {
                    acts.push(Act::ToggleMini);
                }
                // Local | Spotify | Cider switch: each remote source appears while it is open / connected
                let spotify_up = self.sp.client.is_some() || self.sp.running;
                let cider_up = self.cider.conn != crate::cider::Conn::Off;
                if spotify_up || cider_up {
                    ui.add_space(20.0);
                    if w::seg(ui, &self.icons, &s, Ic::Songs, "Local", self.mode == Mode::Local).clicked() {
                        acts.push(Act::SetMode(Mode::Local));
                    }
                }
                if spotify_up {
                    let can = self.sp.client.is_some();
                    let r = w::seg(ui, &self.icons, &s, Ic::Spotify, "Spotify", self.mode == Mode::Spotify);
                    if r.clicked() {
                        if can {
                            acts.push(Act::SetMode(Mode::Spotify));
                        } else {
                            self.page = Page::Settings;
                        }
                    }
                    if !can {
                        r.on_hover_text("Spotify is open: connect your account in Settings");
                    }
                }
                if cider_up {
                    let ready = self.cider.conn == crate::cider::Conn::Ready;
                    let r = w::seg(ui, &self.icons, &s, Ic::Cider, "Cider", self.mode == Mode::Cider);
                    if r.clicked() {
                        if ready {
                            acts.push(Act::SetMode(Mode::Cider));
                        } else {
                            self.page = Page::Settings;
                        }
                    }
                    if !ready {
                        r.on_hover_text("Cider is running: add its API token in Settings");
                    }
                }
                if !tb.controls_left {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(10.0);
                        self.window_controls(ui, &ctx, &tb, &s);
                    });
                }
            });
        });
    }

    fn window_controls(&self, ui: &mut Ui, ctx: &egui::Context, tb: &crate::skin::TitleBar, s: &Scheme) {
        use crate::skin::BtnStyle;
        #[derive(Clone, Copy)]
        enum K {
            Min,
            Max,
            Close,
        }
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let order = if tb.controls_left { [K::Close, K::Min, K::Max] } else { [K::Close, K::Max, K::Min] };
        for k in order {
            let (ic, colr) = match k {
                K::Min => (Ic::Minimize, tb.min_color),
                K::Max => (if maximized { Ic::Restore } else { Ic::Maximize }, tb.max_color),
                K::Close => (Ic::Close, tb.close_color),
            };
            let sz = tb.btn_size.max(8.0);
            let (wd, ht) = if tb.style == BtnStyle::Dots { (sz, sz) } else { (sz * 2.6, sz * 1.9) };
            let (rect, r) = ui.allocate_exact_size(vec2(wd, ht), Sense::click());
            let p = ui.painter();
            match tb.style {
                BtnStyle::Dots => {
                    p.circle_filled(rect.center(), sz / 2.0, col(colr));
                    if r.hovered() {
                        self.icons.paint(p, ic, rect.center(), sz * 0.62, Color32::from_black_alpha(190));
                    }
                }
                BtnStyle::Glyphs => {
                    if r.hovered() {
                        let bg = if matches!(k, K::Close) { col(colr) } else { s.ink(36) };
                        p.rect_filled(rect, s.cr(8.0), bg);
                    }
                    self.icons.paint(p, ic, rect.center(), sz, col(tb.btn_color));
                }
                BtnStyle::Pills => {
                    p.rect_filled(rect, cr(ht / 2.0), if r.hovered() { col(colr) } else { s.ink(28) });
                    self.icons.paint(p, ic, rect.center(), sz * 0.9, col(tb.btn_color));
                }
            }
            if r.clicked() {
                match k {
                    K::Close => ctx.send_viewport_cmd(ViewportCommand::Close),
                    K::Min => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
                    K::Max => ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized)),
                }
            }
        }
    }

    // ------------------------------------------------------------ nav rail
    pub fn nav_rail(&mut self, ui: &mut Ui) {
        let s = self.scheme;
        let wnav = if self.compact { 76.0 } else { s.nav_w };
        Panel::left("nav")
            .exact_size(wnav + 12.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::new().inner_margin(Margin { left: 12, right: 0, top: 2, bottom: 12 }))
            .show(ui, |ui| {
                theme::surface(ui, &s, Kind::Rail, 28.0, 6, |ui| {
                    ui.set_min_size(ui.available_size());
                    let mut items = vec![(Page::Now, Ic::Now, "Now"), (Page::Songs, Ic::Songs, "Songs"), (Page::Playlists, Ic::Playlist, "Playlists"), (Page::Albums, Ic::Album, "Albums"), (Page::Eq, Ic::Eq, "EQ")];
                    if self.sp.client.is_some() {
                        items.push((Page::Spotify, Ic::Spotify, "Spotify"));
                    }
                    if self.cider.conn != crate::cider::Conn::Off {
                        items.push((Page::Cider, Ic::Cider, "Cider"));
                    }
                    items.push((Page::Appearance, Ic::Theme, "Theme"));
                    items.push((Page::Settings, Ic::Settings, "Settings"));
                    items.push((Page::Credits, Ic::Heart, "Credits"));
                    ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        for (pg, ic, lb) in items {
                            if w::nav_item(ui, &self.icons, &s, ic, lb, self.page == pg).clicked() {
                                self.page = pg;
                            }
                        }
                    });
                });
            });
    }

    // ---------------------------------------------------------- player bar
    pub fn player_bar(&mut self, ui: &mut Ui, acts: &mut Vec<Act>) {
        let s = self.scheme;
        let disp = self.display();
        Panel::bottom("player")
            .exact_size(s.player_h + 12.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::new().inner_margin(Margin { left: 12, right: 12, top: 0, bottom: 12 }))
            .show(ui, |ui| {
                theme::surface(ui, &s, Kind::Bar, 32.0, 14, |ui| {
                    ui.set_min_size(ui.available_size());
                    let full = ui.available_rect_before_wrap();
                    let h = full.height();
                    if self.cfg.viz_enabled && self.cfg.viz_player_bar && self.mode == Mode::Local && self.current.is_some() {
                        self.draw_viz(ui, full, self.cfg.viz_style, 0.26);
                    }
                    let (fl, fc) = if self.compact { (0.38, 0.62) } else { (0.29, 0.43) };
                    let wl = full.width() * fl;
                    let wc = full.width() * fc;
                    let left = Rect::from_min_size(full.min, vec2(wl, h));
                    let center = Rect::from_min_size(pos2(full.left() + wl, full.top()), vec2(wc, h));
                    let right = Rect::from_min_max(pos2(center.right(), full.top()), full.max);

                    region(ui, left, Layout::left_to_right(Align::Center), |ui| {
                        self.draw_cover(ui, (h - 4.0).min(80.0), 18.0);
                        ui.vertical(|ui| {
                            ui.set_max_width((wl - 100.0).max(40.0));
                            // centre the text block on the cover instead of hanging from the top
                            let block = match &disp {
                                Some(d) if d.sub.is_some() => 20.0 + 4.0 + 17.0,
                                _ => 20.0,
                            };
                            ui.add_space(((h - block) / 2.0 - 2.0).max(0.0));
                            match &disp {
                                Some(d) => {
                                    ui.add(egui::Label::new(RichText::new(&d.title).size(16.0).strong().color(s.on_surface)).wrap_mode(egui::TextWrapMode::Truncate));
                                    if let Some(sub) = &d.sub {
                                        ui.add(egui::Label::new(RichText::new(sub).size(13.0).color(s.on_surface_var)).wrap_mode(egui::TextWrapMode::Truncate));
                                    }
                                }
                                None => {
                                    ui.label(RichText::new("Nothing playing").color(s.on_surface_var));
                                }
                            }
                        });
                    });

                    region(ui, center, Layout::top_down(Align::Min), |ui| {
                        ui.horizontal(|ui| {
                            let buttons = 38.0 + 42.0 + 52.0 + 42.0 + 38.0 + 4.0 * ui.spacing().item_spacing.x;
                            ui.add_space(((wc - buttons) / 2.0).max(0.0));
                            let on = |b: bool| if b { s.primary } else { s.on_surface_var };
                            if w::icon_button(ui, &self.icons, &s, Ic::Shuffle, 38.0, None, on(self.shuffle)).clicked() {
                                acts.push(Act::Shuffle);
                            }
                            if w::icon_button(ui, &self.icons, &s, Ic::Prev, 42.0, None, s.on_surface).clicked() {
                                acts.push(Act::Prev);
                            }
                            let playing = disp.as_ref().map_or(false, |d| d.playing);
                            if w::icon_button(ui, &self.icons, &s, if playing { Ic::Pause } else { Ic::Play }, 52.0, Some(s.primary), s.on_primary).clicked() {
                                acts.push(Act::Toggle);
                            }
                            if w::icon_button(ui, &self.icons, &s, Ic::Next, 42.0, None, s.on_surface).clicked() {
                                acts.push(Act::Next);
                            }
                            let (ic, c) = match self.repeat {
                                Repeat::Off => (Ic::Repeat, s.on_surface_var),
                                Repeat::All => (Ic::Repeat, s.primary),
                                Repeat::One => (Ic::RepeatOne, s.primary),
                            };
                            if w::icon_button(ui, &self.icons, &s, ic, 38.0, None, c).clicked() {
                                acts.push(Act::Repeat);
                            }
                        });
                        let (pos, dur) = disp.as_ref().map_or((0.0, 0.0), |d| (self.seek_drag.unwrap_or(d.pos), d.dur));
                        // time | seek bar | time, all on one centre line, with fixed-width time labels so the
                        // bar sits exactly under the buttons
                        let row_w = ui.available_width();
                        ui.allocate_ui_with_layout(vec2(row_w, 24.0), Layout::left_to_right(Align::Center), |ui| {
                            let gap = ui.spacing().item_spacing.x;
                            let tw = 44.0;
                            let time = |ui: &mut Ui, t: f64, align: Align| {
                                ui.allocate_ui_with_layout(vec2(tw, 24.0), Layout::left_to_right(Align::Center).with_main_align(align).with_main_justify(true), |ui| {
                                    ui.label(RichText::new(fmt_time(t)).size(12.5).color(s.on_surface_var));
                                });
                            };
                            time(ui, pos, Align::Max);
                            let sw = (row_w - 2.0 * tw - 2.0 * gap).max(60.0);
                            let frac = if dur > 0.0 { (pos / dur) as f32 } else { 0.0 };
                            if let Some((f, fin)) = w::slider(ui, &s, frac, sw) {
                                if dur > 0.0 {
                                    if fin {
                                        self.seek_drag = None;
                                        acts.push(Act::Seek(f as f64 * dur));
                                    } else {
                                        self.seek_drag = Some(f as f64 * dur);
                                    }
                                }
                            }
                            time(ui, dur, Align::Min);
                        });
                    });

                    if !self.compact {
                        region(ui, right, Layout::right_to_left(Align::Center), |ui| {
                            ui.add_space(6.0);
                            if let Some((f, fin)) = w::slider(ui, &s, self.volume, 130.0) {
                                acts.push(Act::Volume(f, fin));
                            }
                            let (rect, _) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
                            self.icons.paint(ui.painter(), Ic::Volume, rect.center(), 20.0, s.on_surface_var);
                        });
                    }
                });
            });
    }

    pub fn draw_cover(&self, ui: &mut Ui, size: f32, radius: f32) {
        let s = self.scheme;
        match &self.cover {
            Some(t) => {
                ui.add(egui::Image::new(egui::load::SizedTexture::new(t.id(), vec2(size, size))).corner_radius(s.cr(radius)));
            }
            None => {
                let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
                ui.painter().rect_filled(rect, s.cr(radius), s.container);
                let ic = if self.score.is_some() && self.mode == Mode::Local { Ic::Piano } else { Ic::Songs };
                self.icons.paint(ui.painter(), ic, rect.center(), size * 0.42, s.on_container);
            }
        }
    }

    // ------------------------------------------------------------- central
    pub fn central(&mut self, ui: &mut Ui, acts: &mut Vec<Act>) {
        egui::CentralPanel::default()
            .frame(Frame::new().inner_margin(Margin { left: 12, right: 12, top: 0, bottom: 12 }))
            .show(ui, |ui| match self.page {
                Page::Now => self.page_now(ui),
                Page::Songs => self.page_songs(ui, acts),
                Page::Playlists => self.page_collection(ui, false, acts),
                Page::Albums => self.page_collection(ui, true, acts),
                Page::Eq => self.page_eq(ui, acts),
                Page::Spotify => self.page_spotify(ui, acts),
                Page::Cider => self.page_cider(ui, acts),
                Page::Appearance => self.page_appearance(ui, acts),
                Page::Settings => self.page_settings(ui, acts),
                Page::Credits => self.page_credits(ui, acts),
            });
    }

    // ------------------------------------------------------- list widgets
    pub fn track_list(&self, ui: &mut Ui, ids: &[u64], coll: Option<(bool, u64)>, acts: &mut Vec<Act>) {
        let s = self.scheme;
        if ids.is_empty() {
            ui.add_space(24.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("Nothing here yet. Drop files or folders onto the window, or use Add files.").color(s.on_surface_var));
            });
            return;
        }
        ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, 54.0, ids.len(), |ui, range| {
            for i in range {
                let id = ids[i];
                let Some(t) = self.lib.get(id) else { continue };
                let playing = self.mode == Mode::Local && self.current == Some(id);
                let sub = t.subtitle();
                let dur = if t.duration_secs > 0.0 { fmt_time(t.duration_secs) } else { String::new() };
                let r = w::row(ui, &s, &t.display_title(), sub.as_deref(), &dur, playing, 36.0);
                let mrect = Rect::from_center_size(pos2(r.rect.right() - 24.0, r.rect.center().y), vec2(32.0, 32.0));
                let more = ui.interact(mrect, ui.id().with(("more", id)), Sense::click());
                let tint = if more.hovered() { s.on_surface } else { s.on_surface_var };
                self.icons.paint(ui.painter(), Ic::More, mrect.center(), 18.0, tint);
                if more.clicked() {
                    acts.push(Act::OpenMenu(id, mrect.left_bottom(), coll));
                } else if r.secondary_clicked() {
                    let p = ui.ctx().pointer_latest_pos().unwrap_or(r.rect.center());
                    acts.push(Act::OpenMenu(id, p, coll));
                } else if r.clicked() {
                    acts.push(Act::Play(ids.to_vec(), i));
                }
            }
        });
    }

    // --------------------------------------------------------------- pages
    fn page_songs(&mut self, ui: &mut Ui, acts: &mut Vec<Act>) {
        let s = self.scheme;
        theme::surface(ui, &s, Kind::Panel, 28.0, 18, |ui| {
            ui.set_min_size(ui.available_size());
            ui.horizontal(|ui| {
                ui.label(RichText::new("Songs").size(26.0).strong());
                ui.label(RichText::new(format!("{} in library", self.lib.tracks.len())).color(s.on_surface_var));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if w::pill_button(ui, &self.icons, &s, Some(Ic::Import), "Import playlist", false).clicked() {
                        acts.push(Act::ImportPlaylist);
                    }
                    let folder = if platform::ANDROID { "Scan Music folder" } else { "Add folder" };
                    if w::pill_button(ui, &self.icons, &s, Some(Ic::Folder), folder, false).clicked() {
                        acts.push(Act::AddFolder);
                    }
                    if w::pill_button(ui, &self.icons, &s, Some(Ic::Plus), "Add files", true).clicked() {
                        acts.push(Act::AddFiles(None));
                    }
                });
            });
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(22.0, 28.0), Sense::hover());
                self.icons.paint(ui.painter(), Ic::Search, rect.center(), 18.0, s.on_surface_var);
                ui.add(TextEdit::singleline(&mut self.search).hint_text("Search title, artist, album, genre").desired_width(f32::INFINITY));
            });
            let ids = self.lib.matching(&self.search);
            self.track_list(ui, &ids, None, acts);
        });
    }

    fn page_collection(&mut self, ui: &mut Ui, album: bool, acts: &mut Vec<Act>) {
        let s = self.scheme;
        let noun = if album { "album" } else { "playlist" };
        let sel = if album { self.sel_album } else { self.sel_playlist };
        let full = ui.available_rect_before_wrap();
        let left = Rect::from_min_size(full.min, vec2(300.0, full.height()));
        let right = Rect::from_min_max(pos2(left.right() + 12.0, full.top()), full.max);

        region(ui, left, Layout::top_down(Align::Min), |ui| {
            theme::surface(ui, &s, Kind::Panel, 28.0, 16, |ui| {
                ui.set_min_size(ui.available_size());
                ui.label(RichText::new(if album { "Albums" } else { "Playlists" }).size(24.0).strong());
                ui.add(TextEdit::singleline(&mut self.new_name).hint_text(format!("New {noun} name")).desired_width(f32::INFINITY));
                if album {
                    ui.add(TextEdit::singleline(&mut self.new_artist).hint_text("Artist (optional)").desired_width(f32::INFINITY));
                }
                ui.horizontal(|ui| {
                    if w::pill_button(ui, &self.icons, &s, Some(Ic::Plus), &format!("Create {noun}"), true).clicked() {
                        acts.push(Act::NewCollection(album));
                    }
                });
                if !album && w::pill_button(ui, &self.icons, &s, Some(Ic::Import), "Import .wpl / .m3u", false).clicked() {
                    acts.push(Act::ImportPlaylist);
                }
                ui.separator();
                ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    for c in self.lib.collections(album) {
                        let sub = if album { c.artist.clone() } else { None };
                        let r = w::row(ui, &s, &c.name, sub.as_deref(), &c.tracks.len().to_string(), sel == Some(c.id), 0.0);
                        if r.clicked() {
                            if album {
                                self.sel_album = Some(c.id)
                            } else {
                                self.sel_playlist = Some(c.id)
                            }
                        }
                    }
                });
            });
        });

        region(ui, right, Layout::top_down(Align::Min), |ui| {
            theme::surface(ui, &s, Kind::Panel, 28.0, 18, |ui| {
                ui.set_min_size(ui.available_size());
                let Some(cid) = sel else {
                    ui.add_space(40.0);
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new(format!("Select or create {} {noun}", if album { "an" } else { "a" })).color(s.on_surface_var));
                    });
                    return;
                };
                let mut ids = vec![];
                let mut changed = false;
                if let Some(c) = self.lib.collections_mut(album).iter_mut().find(|c| c.id == cid) {
                    ids = c.tracks.clone();
                    let r = ui.add(TextEdit::singleline(&mut c.name).font(FontId::proportional(26.0)).desired_width(f32::INFINITY));
                    changed |= r.lost_focus();
                    if album {
                        let mut a = c.artist.clone().unwrap_or_default();
                        let r = ui.add(TextEdit::singleline(&mut a).hint_text("Album artist").desired_width(f32::INFINITY));
                        if r.changed() {
                            c.artist = Some(a.clone()).filter(|x| !x.trim().is_empty());
                        }
                        changed |= r.lost_focus();
                    }
                }
                if changed {
                    self.lib.save();
                }
                ui.horizontal_wrapped(|ui| {
                    if w::pill_button(ui, &self.icons, &s, Some(Ic::Play), "Play", true).clicked() && !ids.is_empty() {
                        acts.push(Act::Play(ids.clone(), 0));
                    }
                    if w::pill_button(ui, &self.icons, &s, Some(Ic::Plus), "Add songs", false).clicked() {
                        acts.push(Act::AddFiles(Some((album, cid))));
                    }
                    if w::pill_button(ui, &self.icons, &s, Some(Ic::Export), "Export .wpl / .m3u", false).clicked() {
                        acts.push(Act::Export(album, cid));
                    }
                    if w::pill_button(ui, &self.icons, &s, Some(Ic::Trash), "Delete", false).clicked() {
                        acts.push(Act::DeleteCollection(album, cid));
                    }
                });
                self.track_list(ui, &ids, Some((album, cid)), acts);
            });
        });
    }

    fn page_spotify(&mut self, ui: &mut Ui, acts: &mut Vec<Act>) {
        let s = self.scheme;
        let full = ui.available_rect_before_wrap();
        let left = Rect::from_min_size(full.min, vec2(320.0, full.height()));
        let right = Rect::from_min_max(pos2(left.right() + 12.0, full.top()), full.max);
        region(ui, left, Layout::top_down(Align::Min), |ui| {
            theme::surface(ui, &s, Kind::Panel, 28.0, 16, |ui| {
                ui.set_min_size(ui.available_size());
                ui.label(RichText::new("Spotify").size(24.0).strong().color(s.primary));
                ui.label(RichText::new("Your playlists").color(s.on_surface_var));
                ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    for p in &self.sp.playlists {
                        if w::row(ui, &s, &p.name, None, &p.total.to_string(), self.sp.sel.as_deref() == Some(&p.id), 0.0).clicked() {
                            acts.push(Act::SpSelect(p.id.clone()));
                        }
                    }
                });
            });
        });
        region(ui, right, Layout::top_down(Align::Min), |ui| {
            theme::surface(ui, &s, Kind::Panel, 28.0, 18, |ui| {
                ui.set_min_size(ui.available_size());
                let Some(id) = self.sp.sel.clone() else {
                    ui.add_space(40.0);
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new("Pick a playlist: playback runs through your Spotify account").color(s.on_surface_var));
                    });
                    return;
                };
                let name = self.sp.playlists.iter().find(|p| p.id == id).map(|p| p.name.clone()).unwrap_or_default();
                ui.horizontal(|ui| {
                    ui.label(RichText::new(name).size(24.0).strong());
                    if w::pill_button(ui, &self.icons, &s, Some(Ic::Play), "Play playlist", true).clicked() {
                        acts.push(Act::SpPlay(id.clone(), None));
                    }
                });
                match self.sp.tracks.get(&id) {
                    None => {
                        ui.label(RichText::new("Loading…").color(s.on_surface_var));
                    }
                    Some(tr) => {
                        ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, 54.0, tr.len(), |ui, range| {
                            for i in range {
                                let t = &tr[i];
                                let sub = [t.artists.as_str(), t.album.as_str()].iter().filter(|x| !x.is_empty()).cloned().collect::<Vec<_>>().join(" • ");
                                let sub = if sub.is_empty() { None } else { Some(sub) };
                                if w::row(ui, &s, &t.name, sub.as_deref(), &fmt_time(t.secs as f64), false, 0.0).clicked() {
                                    acts.push(Act::SpPlay(id.clone(), Some(t.uri.clone())));
                                }
                            }
                        });
                    }
                }
            });
        });
    }

    fn page_now(&mut self, ui: &mut Ui) {
        let s = self.scheme;
        theme::surface(ui, &s, Kind::Panel, 28.0, 20, |ui| {
            ui.set_min_size(ui.available_size());
            let Some(d) = self.display() else {
                ui.add_space(80.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("Play something to see it here").size(18.0).color(s.on_surface_var));
                });
                return;
            };
            let track = if self.mode == Mode::Local { self.current.and_then(|id| self.lib.get(id)).cloned() } else { None };
            let is_midi = self.mode == Mode::Local && self.score.is_some();
            let viz_here = self.cfg.viz_enabled && self.cfg.viz_now && self.mode == Mode::Local && !is_midi;
            let compact = is_midi || viz_here;
            let cover = if is_midi { 84.0 } else if viz_here { 112.0 } else { (ui.available_height() - 24.0).clamp(140.0, 340.0) };
            ui.horizontal(|ui| {
                self.draw_cover(ui, cover, 24.0);
                ui.add_space(6.0);
                // compact header: the title block sits in the middle of the cover's height, not at its top
                let text_h = if compact { 64.0 } else { 0.0 };
                ui.vertical(|ui| {
                    if compact {
                        ui.add_space(((cover - text_h) / 2.0).max(0.0));
                    }
                    ui.label(RichText::new(&d.title).size(if compact { 28.0 } else { 36.0 }).strong().color(s.on_surface));
                    let rows: Vec<(&str, String)> = match &track {
                        Some(t) => {
                            let mut v = vec![];
                            if let Some(a) = &t.artist {
                                v.push(("Artist", a.clone()))
                            }
                            if let Some(a) = &t.album {
                                v.push(("Album", a.clone()))
                            }
                            if let Some(a) = &t.genre {
                                v.push(("Genre", a.clone()))
                            }
                            if let Some(a) = t.year {
                                v.push(("Year", a.to_string()))
                            }
                            if let Some(a) = t.track_no {
                                v.push(("Track", a.to_string()))
                            }
                            if !compact {
                                v.push(("File", t.path.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default()));
                            }
                            v
                        }
                        None => d.sub.clone().map(|x| vec![("Playing", x)]).unwrap_or_default(),
                    };
                    if compact {
                        let line = rows.iter().map(|(_, v)| v.clone()).collect::<Vec<_>>().join("  ·  ");
                        if !line.is_empty() {
                            ui.label(RichText::new(line).size(14.0).color(s.on_surface_var));
                        }
                    } else {
                        for (k, v) in rows {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(k).color(s.on_surface_var).size(13.0));
                                ui.label(RichText::new(v).size(15.0).color(s.on_surface));
                            });
                        }
                    }
                });
                if viz_here {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if w::pill_button(ui, &self.icons, &s, Some(Ic::Close), "Hide", false).clicked() {
                            self.cfg.viz_now = false;
                            self.cfg.save();
                        }
                        let cur = crate::ui_viz::STYLES[(self.cfg.viz_style as usize).min(crate::ui_viz::STYLES.len() - 1)];
                        egui::ComboBox::from_id_salt("now_viz_style").selected_text(cur).width(150.0).show_ui(ui, |ui| {
                            for (i, name) in crate::ui_viz::STYLES.iter().enumerate() {
                                if ui.selectable_label(self.cfg.viz_style as usize == i, *name).clicked() {
                                    self.cfg.viz_style = i as u8;
                                    self.cfg.save();
                                }
                            }
                        });
                        ui.label(RichText::new("Style").size(13.0).color(s.on_surface_var));
                    });
                }
            });
            ui.add_space(14.0);
            if is_midi {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Fall time").size(13.0).color(s.on_surface_var));
                    let r = ui.add(egui::Slider::new(&mut self.cfg.midi_window, 1.5..=10.0).show_value(false));
                    if r.drag_stopped() || (r.changed() && !r.dragged()) {
                        self.cfg.save();
                    }
                });
                let size = ui.available_size();
                self.piano_roll(ui, size);
            } else if viz_here {
                let size = ui.available_size();
                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                ui.painter().rect_filled(rect, cr(24.0), Color32::from_black_alpha(70));
                self.draw_viz(ui, rect.shrink(14.0), self.cfg.viz_style, 1.0);
            } else if self.mode == Mode::Local && !is_midi {
                // visualizers are off by default; offer them right here instead of only in Settings
                ui.add_space(10.0);
                if w::pill_button(ui, &self.icons, &s, Some(Ic::Eq), "Show visualizer", false).clicked() {
                    self.cfg.viz_enabled = true;
                    self.cfg.viz_now = true;
                    self.cfg.save();
                }
            } else if self.cfg.viz_enabled && self.mode != Mode::Local {
                ui.add_space(8.0);
                ui.label(RichText::new("Visualizers need a local audio file: Spotify and Cider audio can't be tapped.").size(13.0).color(s.on_surface_var));
            }
        });
    }

    /// Falling-notes view: big keyboard, glassy notes, hit glow, velocity shading, drum indicator.
    fn piano_roll(&self, ui: &mut Ui, size: egui::Vec2) {
        let s = self.scheme;
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let p = ui.painter_at(rect);
        p.rect_filled(rect, cr(26.0), Color32::from_black_alpha(125));
        p.rect_filled(
            Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + rect.height() * 0.45)),
            CornerRadius { nw: 26, ne: 26, sw: 0, se: 0 },
            Color32::from_white_alpha(5),
        );
        let Some(score) = self.score.clone() else { return };
        let pos = self.position();
        let (lo, hi) = (score.lo, score.hi);
        let kb_h = (rect.height() * 0.24).clamp(72.0, 190.0);
        let kb_top = rect.bottom() - kb_h;
        let whites = (lo..=hi).filter(|p| !is_black(*p)).count().max(1) as f32;
        let kw = rect.width() / whites;
        let mut wx = [0.0f32; 128];
        let mut wi = 0.0f32;
        for pi in lo..=hi {
            if !is_black(pi) {
                wx[pi as usize] = rect.left() + wi * kw;
                wi += 1.0;
            }
        }
        let key_x = |pi: u8| -> (f32, f32) {
            if is_black(pi) {
                (wx[(pi - 1) as usize] + kw * 0.64, kw * 0.62)
            } else {
                (wx[pi as usize], kw)
            }
        };
        let window = self.cfg.midi_window.clamp(1.5, 10.0) as f64;
        let pps = (kb_top - rect.top()) as f64 / window;
        // lanes: black-key columns, octave lines
        for pi in lo..=hi {
            let (x, wd) = key_x(pi);
            if is_black(pi) {
                p.rect_filled(Rect::from_min_max(pos2(x, rect.top()), pos2(x + wd, kb_top)), CornerRadius::ZERO, Color32::from_white_alpha(5));
            }
            if pi % 12 == 0 {
                p.line_segment([pos2(x, rect.top()), pos2(x, kb_top)], Stroke::new(1.0_f32, Color32::from_white_alpha(30)));
            }
        }
        // scrolling time grid (every half second) gives the sense of motion
        let step = 0.5f64;
        let mut t = (pos / step).floor() * step;
        while t <= pos + window + step {
            let y = kb_top - ((t - pos) * pps) as f32;
            if y > rect.top() && y < kb_top {
                let major = ((t / step).round() as i64) % 2 == 0;
                p.line_segment([pos2(rect.left() + 10.0, y), pos2(rect.right() - 10.0, y)], Stroke::new(1.0_f32, Color32::from_white_alpha(if major { 20 } else { 8 })));
            }
            t += step;
        }
        let mut active = [None::<(u8, u8)>; 128];
        let mut drum = 0.0f32;
        let first = score.notes.partition_point(|n| n.start < pos - 40.0);
        for n in &score.notes[first..] {
            if n.start > pos + window {
                break;
            }
            if n.ch == 9 {
                let age = pos - n.start;
                if (0.0..0.14).contains(&age) {
                    drum = drum.max((1.0 - (age / 0.14) as f32) * (0.4 + 0.6 * n.vel as f32 / 127.0));
                }
                continue;
            }
            if n.end < pos || n.pitch < lo || n.pitch > hi {
                continue;
            }
            let (x, wd) = key_x(n.pitch);
            let y_bot = kb_top - ((n.start - pos).max(0.0) * pps) as f32;
            let y_top = (kb_top - ((n.end - pos) * pps) as f32).max(rect.top());
            let on = n.start <= pos;
            if on {
                active[n.pitch as usize] = Some((n.ch, n.vel));
            }
            let vb = 0.5 + 0.5 * (n.vel as f32 / 127.0);
            let c = hsl(n.ch as f32 * 47.0 + 190.0, 0.78, if on { 0.50 + 0.22 * vb } else { 0.36 + 0.22 * vb });
            let r = Rect::from_min_max(pos2(x + 1.0, y_top), pos2(x + wd - 1.0, (y_bot - 1.0).max(y_top + 2.0)));
            let rad = cr((wd * 0.35).min(7.0));
            if on {
                p.rect_filled(r.expand(4.0), cr(10.0), Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 46));
            }
            p.rect_filled(r, rad, c);
            let hx = r.left() + wd * 0.14;
            p.rect_filled(
                Rect::from_min_max(pos2(hx, r.top() + 2.0), pos2(hx + (wd * 0.22).max(2.0), (r.bottom() - 2.0).max(r.top() + 3.0))),
                cr(3.0),
                Color32::from_white_alpha(if on { 70 } else { 40 }),
            );
            p.rect_stroke(r, rad, Stroke::new(1.0_f32, Color32::from_white_alpha(if on { 170 } else { 70 })), StrokeKind::Inside);
        }
        // hit line + sparks on the keys that are sounding
        p.line_segment([pos2(rect.left(), kb_top), pos2(rect.right(), kb_top)], Stroke::new(9.0_f32, Color32::from_rgba_unmultiplied(s.primary.r(), s.primary.g(), s.primary.b(), 36)));
        p.line_segment([pos2(rect.left(), kb_top), pos2(rect.right(), kb_top)], Stroke::new(2.5_f32, s.primary));
        for pi in lo..=hi {
            if let Some((ch, vel)) = active[pi as usize] {
                let (x, wd) = key_x(pi);
                let c = hsl(ch as f32 * 47.0 + 190.0, 0.8, 0.65);
                let k = 0.5 + 0.5 * vel as f32 / 127.0;
                p.circle_filled(pos2(x + wd / 2.0, kb_top), wd * 1.2 * k, Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 40));
                p.circle_filled(pos2(x + wd / 2.0, kb_top), wd * 0.6 * k, Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 95));
                p.circle_filled(pos2(x + wd / 2.0, kb_top), wd * 0.25 * k, Color32::from_white_alpha(200));
            }
        }
        // keyboard
        let kb = Rect::from_min_max(pos2(rect.left(), kb_top), rect.max);
        p.rect_filled(kb, CornerRadius { nw: 0, ne: 0, sw: 26, se: 26 }, Color32::from_black_alpha(160));
        for pi in (lo..=hi).filter(|p| !is_black(*p)) {
            let (x, wd) = key_x(pi);
            let down = active[pi as usize];
            let top = kb_top + 4.0 + if down.is_some() { 2.0 } else { 0.0 };
            let base = down.map_or(Color32::from_gray(238), |(ch, _)| hsl(ch as f32 * 47.0 + 190.0, 0.72, 0.64));
            let kr = Rect::from_min_max(pos2(x + 0.8, top), pos2(x + wd - 0.8, rect.bottom() - 5.0));
            p.rect_filled(kr, cr(6.0), base);
            if down.is_none() {
                p.rect_filled(Rect::from_min_max(pos2(kr.left(), kr.top() + kr.height() * 0.7), kr.max), cr(6.0), Color32::from_black_alpha(24));
            }
            if pi % 12 == 0 {
                p.text(pos2(x + wd / 2.0, rect.bottom() - 16.0), Align2::CENTER_CENTER, note_name(pi), FontId::proportional((wd * 0.42).clamp(8.0, 13.0)), Color32::from_gray(105));
            }
        }
        for pi in (lo..=hi).filter(|p| is_black(*p)) {
            let (x, wd) = key_x(pi);
            let down = active[pi as usize];
            let bottom = kb_top + kb_h * 0.62 + if down.is_some() { 2.0 } else { 0.0 };
            let c = down.map_or(Color32::from_gray(24), |(ch, _)| hsl(ch as f32 * 47.0 + 190.0, 0.75, 0.46));
            let kr = Rect::from_min_max(pos2(x, kb_top + 4.0), pos2(x + wd, bottom));
            p.rect_filled(kr, cr(5.0), c);
            p.rect_filled(Rect::from_min_max(pos2(x + wd * 0.2, kr.top() + 4.0), pos2(x + wd * 0.45, (kr.bottom() - 10.0).max(kr.top() + 6.0))), cr(3.0), Color32::from_white_alpha(38));
        }
        // note names chip + drum indicator
        let names: Vec<String> = (0..128u8).filter(|i| active[*i as usize].is_some()).map(note_name).collect();
        let label = if names.is_empty() { "—".to_string() } else { names.join("  ") };
        let wchip = label.chars().count() as f32 * 10.5 + 28.0;
        p.rect_filled(Rect::from_min_size(rect.left_top() + vec2(14.0, 14.0), vec2(wchip.min(rect.width() - 150.0).max(40.0), 30.0)), cr(15.0), Color32::from_black_alpha(130));
        p.text(rect.left_top() + vec2(28.0, 29.0), Align2::LEFT_CENTER, label, FontId::proportional(17.0), Color32::WHITE);
        if score.has_drums {
            let pill = Rect::from_min_size(pos2(rect.right() - 100.0, rect.top() + 14.0), vec2(86.0, 30.0));
            p.rect_filled(pill, cr(15.0), Color32::from_rgba_unmultiplied(255, 170, 60, (36.0 + 160.0 * drum) as u8));
            p.text(pill.center(), Align2::CENTER_CENTER, "DRUMS", FontId::proportional(13.0), Color32::from_white_alpha((120.0 + 135.0 * drum) as u8));
        }
    }

    fn page_settings(&mut self, ui: &mut Ui, acts: &mut Vec<Act>) {
        let s = self.scheme;
        theme::surface(ui, &s, Kind::Panel, 28.0, 20, |ui| {
            ui.set_min_size(ui.available_size());
            ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Settings").size(26.0).strong());
                    ui.label(RichText::new(format!("{} {}", self.brand(), crate::VERSION_LABEL)).color(s.on_surface_var));
                });
                ui.add_space(8.0);
                self.viz_settings_ui(ui, &s);
                ui.add_space(14.0);
                ui.label(RichText::new("Spotify").size(18.0).strong().color(s.primary));
                ui.label(RichText::new("1. Create an app at developer.spotify.com/dashboard.\n2. Add the redirect URI below. 3. Paste its Client ID here and connect.\nPlayback needs Spotify Premium and an open Spotify device.").color(s.on_surface_var));
                ui.horizontal(|ui| {
                    ui.label("Redirect URI");
                    ui.code(crate::spotify::REDIRECT);
                });
                ui.add(TextEdit::singleline(&mut self.cfg.spotify_client_id).hint_text("Client ID").desired_width(420.0));
                ui.horizontal(|ui| {
                    let label = if self.sp.client.is_some() { "Reconnect" } else if self.sp.busy { "Waiting for browser…" } else { "Connect Spotify" };
                    if w::pill_button(ui, &self.icons, &s, Some(Ic::Spotify), label, true).clicked() && !self.sp.busy {
                        acts.push(Act::Login);
                    }
                    ui.label(RichText::new(&self.sp.status).color(s.on_surface_var));
                });
                if ui.checkbox(&mut self.cfg.auto_switch, "Switch to Spotify / Cider mode automatically when they open").changed() {
                    self.cfg.save();
                }
                ui.label(RichText::new(if self.sp.running { "Spotify desktop: running" } else { "Spotify desktop: not running" }).color(s.on_surface_var));

                ui.add_space(14.0);
                ui.label(RichText::new("Cider (Apple Music), v4.1+").size(18.0).strong().color(s.primary));
                ui.label(RichText::new("Open Cider → Settings → Connectivity → Manage External Application Access: enable the RPC server, generate an API token (or turn auth off) and paste it here. Port is 10767 unless you changed it.").color(s.on_surface_var));
                self.cider_fields(ui, &s);

                ui.add_space(14.0);
                ui.label(RichText::new("Discord presence").size(18.0).strong().color(s.primary));
                ui.label(RichText::new("Shows “Listening to <song>” with artist and cover, and is hidden while Spotify mode is active (Spotify has its own). Create an application at discord.com/developers/applications named GlassAmp, upload assets/logo.png as an art asset called glassamp_logo, then paste the Application ID here.").color(s.on_surface_var));
                let mut dcc = false;
                dcc |= ui.checkbox(&mut self.cfg.discord_enabled, "Enable Discord rich presence").changed();
                dcc |= ui.add(TextEdit::singleline(&mut self.cfg.discord_client_id).hint_text(if crate::discord::DEFAULT_APP_ID.is_empty() { "Discord Application ID" } else { "Discord Application ID (empty = built-in)" }).desired_width(320.0)).changed();
                dcc |= ui.checkbox(&mut self.cfg.discord_idle, "Show the app name when nothing is playing").changed();
                dcc |= ui.checkbox(&mut self.cfg.discord_timestamps, "Show elapsed / remaining time").changed();
                dcc |= ui.checkbox(&mut self.cfg.discord_cover, "Look up cover art online (sends artist + title to Apple's iTunes Search)").changed();
                if dcc {
                    self.cfg.save();
                }

                ui.add_space(14.0);
                ui.label(RichText::new("Library").size(18.0).strong().color(s.primary));
                ui.label(format!("{} tracks · {} playlists · {} albums", self.lib.tracks.len(), self.lib.playlists.len(), self.lib.albums.len()));
                ui.label(RichText::new(format!("Data folder: {}", crate::model::data_dir().display())).color(s.on_surface_var));
                ui.label(RichText::new("Formats: MP3, FLAC, OGG, Opus, WAV, M4A/AAC, AIFF, ANCLE (.ancl), ANLE (.anne), MIDI").color(s.on_surface_var));
                #[cfg(not(target_os = "android"))]
                ui.label(
                    RichText::new(match crate::ancle::status() {
                        Ok(v) => format!("ANCLE: libancle {v} loaded"),
                        Err(e) => format!("ANCLE: {e}"),
                    })
                    .color(s.on_surface_var),
                );
                #[cfg(not(target_os = "android"))]
                ui.label(
                    RichText::new(match crate::anle::status() {
                        Ok(p) => format!("ANLE: decoder {p}"),
                        Err(e) => format!("ANLE: {e}"),
                    })
                    .color(s.on_surface_var),
                );
                ui.label(RichText::new(format!("Equalizer presets (.gaeq): {}", crate::eq::eq_dir().display())).color(s.on_surface_var));
                ui.add_space(14.0);
                ui.label(RichText::new("Shortcuts").size(18.0).strong().color(s.primary));
                ui.label("Space: play / pause     Ctrl + ← / →: previous / next     Right-click a song: menu");
                ui.label(RichText::new(if self.rs.is_some() { "Renderer: wgpu + egui_glass (GPU liquid glass)" } else { "Renderer: no wgpu: flat fallback" }).color(s.on_surface_var));
            });
        });
    }

    // ------------------------------------------------------------- credits
    fn page_credits(&mut self, ui: &mut Ui, acts: &mut Vec<Act>) {
        let s = self.scheme;
        let brand = self.brand();
        theme::surface(ui, &s, Kind::Panel, 28.0, 20, |ui| {
            ui.set_min_size(ui.available_size());
            ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(vec2(28.0, 34.0), Sense::hover());
                    self.icons.paint(ui.painter(), Ic::Heart, rect.center(), 24.0, s.primary);
                    ui.label(RichText::new(format!("{brand} credits")).size(26.0).strong());
                });
                ui.label(RichText::new("The people behind this player.").color(s.on_surface_var));
                ui.add_space(10.0);

                // --- Claude
                Frame::new()
                    .fill(s.ink(16))
                    .corner_radius(s.cr(26.0))
                    .stroke(Stroke::new(1.0_f32, s.ink(28)))
                    .inner_margin(Margin::same(18))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let (rect, _) = ui.allocate_exact_size(vec2(96.0, 96.0), Sense::hover());
                            let p = ui.painter();
                            p.circle_filled(rect.center(), 48.0, s.container);
                            p.circle_stroke(rect.center(), 47.0, Stroke::new(2.0_f32, s.primary));
                            self.icons.paint(p, Ic::Theme, rect.center(), 54.0, s.primary);
                            ui.vertical(|ui| {
                                ui.label(RichText::new("Claude").size(24.0).strong().color(s.on_surface));
                                ui.label(RichText::new("Claude Sonnet 5.5 (AI): made everything: code, UI, icons, audio engine, MIDI player").size(14.0).color(s.primary));
                                ui.add_space(4.0);
                                ui.label(RichText::new("“Wrote every line without ever running it. Ethan's bug reports did the rest.”").italics().size(15.0).color(s.on_surface_var));
                            });
                        });
                    });
                ui.add_space(8.0);

                // --- EthanMG250
                let (ethan, rayla) = (self.ethan.clone(), self.rayla.clone());
                self.credit_card(ui, ethan.as_ref(), "EthanMG250", "Ideas, testing & bug reports", "js a test for Claude.", Some(("YouTube.com/@ethanmg250", "https://www.youtube.com/@ethanmg250")), acts);
                ui.add_space(8.0);
                // --- Rayla
                self.credit_card(ui, rayla.as_ref(), "Rayla", "Linux port, ANCLE & ANLE playback, testing", "Meep", Some(("github.com/trail-b1az3r", "https://github.com/trail-b1az3r")), acts);

                ui.add_space(14.0);
                ui.label(RichText::new(format!("{brand} {}", crate::VERSION_LABEL)).color(s.on_surface_var));
                ui.label(RichText::new("Built with egui, egui_glass, Symphonia, rodio, lofty, midly, rspotify.").size(12.5).color(s.on_surface_var));
            });
        });
    }

    /// One person on the Credits page: round avatar, name, role, quote and an optional link.
    fn credit_card(&self, ui: &mut Ui, avatar: Option<&egui::TextureHandle>, name: &str, role: &str, quote: &str, link: Option<(&str, &str)>, acts: &mut Vec<Act>) {
        let s = self.scheme;
        Frame::new()
            .fill(s.ink(16))
            .corner_radius(s.cr(26.0))
            .stroke(Stroke::new(1.0_f32, s.ink(28)))
            .inner_margin(Margin::same(18))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    match avatar {
                        Some(t) => {
                            let r = ui.add(egui::Image::new(egui::load::SizedTexture::new(t.id(), vec2(96.0, 96.0))).corner_radius(cr(48.0)));
                            ui.painter().circle_stroke(r.rect.center(), 47.0, Stroke::new(2.0_f32, s.primary));
                        }
                        None => {
                            let (rect, _) = ui.allocate_exact_size(vec2(96.0, 96.0), Sense::hover());
                            ui.painter().circle_filled(rect.center(), 48.0, s.container);
                        }
                    }
                    ui.vertical(|ui| {
                        ui.label(RichText::new(name).size(24.0).strong().color(s.on_surface));
                        ui.label(RichText::new(role).size(14.0).color(s.primary));
                        ui.add_space(4.0);
                        ui.label(RichText::new(format!("“{quote}”")).italics().size(15.0).color(s.on_surface_var));
                        if let Some((label, url)) = link {
                            ui.add_space(6.0);
                            if w::pill_button(ui, &self.icons, &s, Some(Ic::Link), label, true).clicked() {
                                acts.push(Act::OpenUrl(url.to_string()));
                            }
                        }
                    });
                });
            });
    }

    // ------------------------------------------------------------ overlays
    pub fn overlays(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        let s = self.scheme;

        // row menu (liquid-glass popup)
        if let Some(m) = self.menu.clone() {
            let mut close = false;
            let area = egui::Area::new(Id::new("row_menu")).order(egui::Order::Foreground).fixed_pos(m.pos).show(ctx, |ui| {
                theme::surface(ui, &s, Kind::Bar, 22.0, 8, |ui| {
                    ui.set_min_width(240.0);
                    ui.set_max_width(260.0);
                    ui.spacing_mut().item_spacing = vec2(0.0, 2.0);
                    if w::menu_item(ui, &self.icons, &s, Ic::Play, "Play", false).clicked() {
                        acts.push(Act::Play(vec![m.track], 0));
                        close = true;
                    }
                    if w::menu_item(ui, &self.icons, &s, Ic::Edit, "Edit metadata…", false).clicked() {
                        acts.push(Act::Edit(m.track));
                        close = true;
                    }
                    for (album, head) in [(false, "Add to playlist"), (true, "Add to album")] {
                        w::menu_heading(ui, &s, head);
                        let list = self.lib.collections(album);
                        if list.is_empty() {
                            w::menu_note(ui, &s, "None yet, create one first");
                        }
                        for c in list {
                            if w::menu_item(ui, &self.icons, &s, Ic::Plus, &c.name, false).clicked() {
                                acts.push(Act::AddTo(album, c.id, m.track));
                                close = true;
                            }
                        }
                    }
                    ui.add_space(4.0);
                    if let Some((album, cid)) = m.coll {
                        if w::menu_item(ui, &self.icons, &s, Ic::Minus, "Remove from this list", false).clicked() {
                            acts.push(Act::RemoveFrom(album, cid, m.track));
                            close = true;
                        }
                    }
                    if w::menu_item(ui, &self.icons, &s, Ic::Trash, "Remove from library", true).clicked() {
                        acts.push(Act::DeleteTrack(m.track));
                        close = true;
                    }
                });
            });
            let rect = area.response.rect;
            let (pressed, pos) = ctx.input(|i| (i.pointer.any_pressed(), i.pointer.interact_pos()));
            if pressed && self.frame_no > m.opened + 1 && pos.map_or(true, |p| !rect.contains(p)) {
                close = true;
            }
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                close = true;
            }
            if close {
                self.menu = None;
            }
        }

        // edit metadata dialog
        if let Some(mut e) = self.edit.take() {
            let (mut keep, mut save) = (true, false);
            egui::Window::new("Edit metadata").collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                ui.label(RichText::new("Leave a field empty to remove it. An empty title shows the file name.").color(s.on_surface_var).size(12.5));
                egui::Grid::new("edit_grid").num_columns(2).spacing([12.0, 10.0]).show(ui, |ui| {
                    for (label, val) in [("Title", &mut e.title), ("Artist", &mut e.artist), ("Album", &mut e.album), ("Genre", &mut e.genre), ("Year", &mut e.year), ("Track #", &mut e.track)] {
                        ui.label(label);
                        ui.add(TextEdit::singleline(val).desired_width(280.0));
                        ui.end_row();
                    }
                });
                ui.horizontal(|ui| {
                    if w::pill_button(ui, &self.icons, &s, None, "Save", true).clicked() {
                        save = true;
                        keep = false;
                    }
                    if w::pill_button(ui, &self.icons, &s, None, "Cancel", false).clicked() {
                        keep = false;
                    }
                });
            });
            if save {
                self.apply_edit(e);
            } else if keep {
                self.edit = Some(e);
            }
        }

        // toast
        if let Some((m, _)) = &self.toast {
            egui::Area::new(Id::new("toast"))
                .anchor(Align2::CENTER_BOTTOM, [0.0, -(if self.mini { 16.0 } else { s.player_h + 34.0 })])
                .order(egui::Order::Tooltip)
                .show(ctx, |ui| {
                    Frame::new()
                        .fill(s.secondary_container)
                        .corner_radius(cr(20.0))
                        .stroke(Stroke::new(1.0_f32, s.ink(60)))
                        .inner_margin(Margin::symmetric(20, 12))
                        .show(ui, |ui| ui.label(RichText::new(m).color(s.on_secondary_container)));
                });
        }
    }
}
