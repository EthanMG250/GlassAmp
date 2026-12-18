//! Cider page + settings fields, and edge-resize grips for platforms without native borders (Linux).
use crate::app::*;
use crate::cider::Conn;
use crate::icons::Ic;
use crate::platform;
use crate::theme::{self, Kind, Scheme};
use crate::widgets as w;
use egui::{pos2, vec2, Color32, CursorIcon, Id, Rect, RichText, ScrollArea, Sense, TextEdit, Ui, ViewportCommand};

impl App {
    pub fn cider_status_text(&self, s: &Scheme) -> (String, Color32) {
        match self.cider.conn {
            Conn::Ready => ("Connected".to_string(), Color32::from_rgb(120, 220, 140)),
            Conn::NoAuth => ("API token needed".to_string(), Color32::from_rgb(255, 200, 100)),
            Conn::Error(c) => (format!("Cider answered HTTP {c}"), Color32::from_rgb(255, 140, 120)),
            Conn::Off => ("Not running, or its RPC server is off".to_string(), s.on_surface_var),
        }
    }

    /// Port + token fields (used on the Cider page and in Settings).
    pub fn cider_fields(&mut self, ui: &mut Ui, s: &Scheme) {
        let mut ch = false;
        ui.horizontal_wrapped(|ui| {
            ui.label("Port");
            if ui.add(TextEdit::singleline(&mut self.cider.port_text).desired_width(70.0)).changed() {
                if let Ok(v) = self.cider.port_text.trim().parse::<u16>() {
                    self.cfg.cider_port = v;
                    ch = true;
                }
            }
            ui.label("API token");
            ch |= ui
                .add(TextEdit::singleline(&mut self.cfg.cider_token).password(true).hint_text("apptoken (leave empty if auth is off)").desired_width(260.0))
                .changed();
        });
        if ch {
            self.cfg.save();
            self.push_cider_settings();
        }
        let (txt, c) = self.cider_status_text(s);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Status:").color(s.on_surface_var));
            ui.label(RichText::new(txt).color(c));
        });
    }

    pub fn page_cider(&mut self, ui: &mut Ui, acts: &mut Vec<Act>) {
        let s = self.scheme;
        theme::surface(ui, &s, Kind::Panel, 28.0, 20, |ui| {
            ui.set_min_size(ui.available_size());
            ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(vec2(28.0, 34.0), Sense::hover());
                    self.icons.paint(ui.painter(), Ic::Cider, rect.center(), 24.0, s.primary);
                    ui.label(RichText::new("Cider").size(26.0).strong());
                });
                ui.label(RichText::new("Apple Music through Cider (v4.1+): GlassAmp shows what is playing and controls it. Audio, its own EQ and Discord presence stay inside Cider.").color(s.on_surface_var));
                ui.add_space(4.0);
                self.cider_fields(ui, &s);
                ui.add_space(6.0);
                match self.cider.conn {
                    Conn::Ready => {
                        ui.horizontal(|ui| {
                            let wd = (ui.available_width() - 140.0).max(120.0);
                            ui.add(TextEdit::singleline(&mut self.cider.link).hint_text("Paste an Apple Music link (song, album, playlist) to play it").desired_width(wd));
                            if w::pill_button(ui, &self.icons, &s, Some(Ic::Play), "Play link", true).clicked() {
                                acts.push(Act::CiderPlayUrl(self.cider.link.clone()));
                            }
                        });
                        if self.mode != Mode::Cider && w::pill_button(ui, &self.icons, &s, Some(Ic::Cider), "Switch to Cider mode", false).clicked() {
                            acts.push(Act::SetMode(Mode::Cider));
                        }
                        ui.add_space(6.0);
                        ui.label(RichText::new("Queue").size(18.0).strong().color(s.primary));
                        let n = self.cider.queue.len();
                        if n == 0 {
                            ui.label(RichText::new("The queue is empty or still loading…").color(s.on_surface_var));
                        } else {
                            ScrollArea::vertical().id_salt("cider_queue").max_height(440.0).auto_shrink([false, true]).show_rows(ui, 54.0, n, |ui, range| {
                                for i in range {
                                    let it = &self.cider.queue[i];
                                    let title = if it.name.is_empty() { "Unknown" } else { it.name.as_str() };
                                    let sub = if it.artist.is_empty() { None } else { Some(it.artist.as_str()) };
                                    if w::row(ui, &s, title, sub, "", it.current, 0.0).clicked() {
                                        acts.push(Act::CiderPlayItem(it.id.clone(), it.kind.clone()));
                                    }
                                }
                            });
                        }
                    }
                    Conn::NoAuth => {
                        ui.label(RichText::new("Cider answered, but it needs an API token. In Cider open Settings → Connectivity → Manage External Application Access, generate a token (or turn authentication off) and paste it above.").color(s.on_surface_var));
                    }
                    Conn::Error(_) => {
                        ui.label(RichText::new("Cider answered with an unexpected error. Check the port above matches Cider's RPC port (default 10767).").color(s.on_surface_var));
                    }
                    Conn::Off => {
                        ui.label(RichText::new("Open Cider and make sure its RPC server is enabled (Settings → Connectivity). GlassAmp connects automatically as soon as it answers on localhost.").color(s.on_surface_var));
                    }
                }
            });
        });
    }

    /// Invisible grips around the window edge so an undecorated window can be resized on Linux.
    pub fn resize_grips(&self, ui: &mut Ui) {
        if cfg!(windows) || platform::ANDROID {
            return;
        }
        let ctx = ui.ctx().clone();
        let (maxed, full) = ctx.input(|i| (i.viewport().maximized.unwrap_or(false), i.viewport().fullscreen.unwrap_or(false)));
        if maxed || full {
            return;
        }
        use egui::viewport::ResizeDirection as D;
        let r = ui.max_rect();
        let (t, c) = (6.0f32, 16.0f32);
        let zones = [
            (D::North, Rect::from_min_max(pos2(r.left() + c, r.top()), pos2(r.right() - c, r.top() + t)), CursorIcon::ResizeVertical),
            (D::South, Rect::from_min_max(pos2(r.left() + c, r.bottom() - t), pos2(r.right() - c, r.bottom())), CursorIcon::ResizeVertical),
            (D::West, Rect::from_min_max(pos2(r.left(), r.top() + c), pos2(r.left() + t, r.bottom() - c)), CursorIcon::ResizeHorizontal),
            (D::East, Rect::from_min_max(pos2(r.right() - t, r.top() + c), pos2(r.right(), r.bottom() - c)), CursorIcon::ResizeHorizontal),
            (D::NorthWest, Rect::from_min_size(r.left_top(), vec2(c, c)), CursorIcon::ResizeNwSe),
            (D::NorthEast, Rect::from_min_size(pos2(r.right() - c, r.top()), vec2(c, c)), CursorIcon::ResizeNeSw),
            (D::SouthWest, Rect::from_min_size(pos2(r.left(), r.bottom() - c), vec2(c, c)), CursorIcon::ResizeNeSw),
            (D::SouthEast, Rect::from_min_size(pos2(r.right() - c, r.bottom() - c), vec2(c, c)), CursorIcon::ResizeNwSe),
        ];
        for (i, (dir, rect, cur)) in zones.into_iter().enumerate() {
            let resp = ui.interact(rect, Id::new(("resize_grip", i)), Sense::drag());
            if resp.hovered() {
                ctx.set_cursor_icon(cur);
            }
            if resp.drag_started() {
                ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
            }
        }
    }
}
