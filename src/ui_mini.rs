//! Mini mode: a small (optionally always-on-top) glass strip with cover, title, artist and controls.
use crate::app::*;
use crate::icons::Ic;
use crate::theme::{self, Kind};
use crate::ui_main::{fmt_time, region};
use crate::widgets as w;
use egui::{pos2, vec2, Align, Context, Frame, Id, Layout, Margin, Rect, RichText, Sense, Ui, ViewportCommand};

const MINI_SIZE: egui::Vec2 = egui::vec2(480.0, 184.0);

impl App {
    pub fn set_mini(&mut self, ctx: &Context, on: bool) {
        if on == self.mini {
            return;
        }
        if on {
            self.normal_size = ctx.input(|i| i.viewport().inner_rect.map(|r| r.size()));
            ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
            ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(vec2(360.0, 150.0)));
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(MINI_SIZE));
            if self.cfg.mini_on_top {
                ctx.send_viewport_cmd(ViewportCommand::WindowLevel(egui::viewport::WindowLevel::AlwaysOnTop));
            }
        } else {
            ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(vec2(900.0, 600.0)));
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(self.normal_size.unwrap_or(vec2(1240.0, 800.0))));
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(egui::viewport::WindowLevel::Normal));
        }
        self.mini = on;
    }

    pub fn mini_ui(&mut self, ui: &mut Ui, acts: &mut Vec<Act>) {
        let s = self.scheme;
        let disp = self.display();
        let ctx = ui.ctx().clone();
        let full = ui.max_rect();
        // drag the whole strip to move it, double-click to expand again
        let drag = ui.interact(full, Id::new("mini_drag"), Sense::click_and_drag());
        if drag.drag_started() {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if drag.double_clicked() {
            acts.push(Act::ToggleMini);
        }
        egui::CentralPanel::default().frame(Frame::new().inner_margin(Margin::same(8))).show(ui, |ui| {
            theme::surface(ui, &s, Kind::Bar, 30.0, 12, |ui| {
                ui.set_min_size(ui.available_size());
                let r = ui.available_rect_before_wrap();
                if self.cfg.viz_enabled && self.cfg.viz_mini && self.mode == Mode::Local && self.current.is_some() {
                    self.draw_viz(ui, r, self.cfg.viz_style, 0.30);
                }
                let cs = r.height().min(112.0);
                let left = Rect::from_min_size(r.min, vec2(cs, cs));
                let right = Rect::from_min_max(pos2(r.left() + cs + 14.0, r.top()), r.max);
                let btns = Rect::from_min_size(pos2(r.right() - 76.0, r.top()), vec2(76.0, 30.0));

                region(ui, left, Layout::top_down(Align::Min), |ui| {
                    self.draw_cover(ui, cs, 20.0);
                });
                region(ui, btns, Layout::right_to_left(Align::Center), |ui| {
                    if w::icon_button(ui, &self.icons, &s, Ic::Close, 28.0, None, s.on_surface_var).on_hover_text("Close").clicked() {
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
                    if w::icon_button(ui, &self.icons, &s, Ic::Expand, 28.0, None, s.on_surface_var).on_hover_text("Back to the full window").clicked() {
                        acts.push(Act::ToggleMini);
                    }
                });
                region(ui, right, Layout::top_down(Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    ui.set_max_width((right.width() - 80.0).max(60.0));
                    match &disp {
                        Some(d) => {
                            ui.add(egui::Label::new(RichText::new(&d.title).size(17.0).strong().color(s.on_surface)).wrap_mode(egui::TextWrapMode::Truncate));
                            if let Some(sub) = &d.sub {
                                ui.add(egui::Label::new(RichText::new(sub).size(13.0).color(s.on_surface_var)).wrap_mode(egui::TextWrapMode::Truncate));
                            } else {
                                ui.add_space(15.0);
                            }
                        }
                        None => {
                            ui.label(RichText::new("Nothing playing").color(s.on_surface_var));
                            ui.add_space(15.0);
                        }
                    }
                    ui.set_max_width(right.width());
                    ui.horizontal(|ui| {
                        let on = |b: bool| if b { s.primary } else { s.on_surface_var };
                        if w::icon_button(ui, &self.icons, &s, Ic::Shuffle, 32.0, None, on(self.shuffle)).clicked() {
                            acts.push(Act::Shuffle);
                        }
                        if w::icon_button(ui, &self.icons, &s, Ic::Prev, 36.0, None, s.on_surface).clicked() {
                            acts.push(Act::Prev);
                        }
                        let playing = disp.as_ref().map_or(false, |d| d.playing);
                        if w::icon_button(ui, &self.icons, &s, if playing { Ic::Pause } else { Ic::Play }, 44.0, Some(s.primary), s.on_primary).clicked() {
                            acts.push(Act::Toggle);
                        }
                        if w::icon_button(ui, &self.icons, &s, Ic::Next, 36.0, None, s.on_surface).clicked() {
                            acts.push(Act::Next);
                        }
                        let (ic, c) = match self.repeat {
                            Repeat::Off => (Ic::Repeat, s.on_surface_var),
                            Repeat::All => (Ic::Repeat, s.primary),
                            Repeat::One => (Ic::RepeatOne, s.primary),
                        };
                        if w::icon_button(ui, &self.icons, &s, ic, 32.0, None, c).clicked() {
                            acts.push(Act::Repeat);
                        }
                        if w::icon_button(ui, &self.icons, &s, Ic::Pin, 30.0, None, on(self.cfg.mini_on_top)).on_hover_text("Keep on top").clicked() {
                            acts.push(Act::TogglePin);
                        }
                    });
                    let (pos, dur) = disp.as_ref().map_or((0.0, 0.0), |d| (self.seek_drag.unwrap_or(d.pos), d.dur));
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(fmt_time(pos)).size(12.0).color(s.on_surface_var));
                        let sw = (ui.available_width() - 48.0).max(50.0);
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
                        ui.label(RichText::new(fmt_time(dur)).size(12.0).color(s.on_surface_var));
                    });
                });
            });
        });
    }
}
