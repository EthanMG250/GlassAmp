//! Equalizer page: response curve, 10 band sliders + preamp, presets, custom presets (.gaeq).
use crate::app::*;
use crate::eq::{self, BANDS, FREQS, LABELS, RANGE_DB};
use crate::icons::Ic;
use crate::theme::{self, cr, Kind};
use crate::widgets as w;
use egui::{pos2, vec2, Align, Align2, FontId, Layout, RichText, ScrollArea, Sense, Stroke, TextEdit, Ui};

impl App {
    pub fn page_eq(&mut self, ui: &mut Ui, acts: &mut Vec<Act>) {
        let s = self.scheme;
        let brand = self.brand();
        theme::surface(ui, &s, Kind::Panel, 28.0, 20, |ui| {
            ui.set_min_size(ui.available_size());
            ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(vec2(28.0, 34.0), Sense::hover());
                    self.icons.paint(ui.painter(), Ic::Eq, rect.center(), 24.0, s.primary);
                    ui.label(RichText::new(format!("{brand} Equalizer")).size(26.0).strong());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let mut on = self.eq.enabled;
                        if ui.checkbox(&mut on, "Enabled").changed() {
                            self.eq.enabled = on;
                            self.eq_dirty = true;
                        }
                    });
                });
                ui.label(RichText::new("10-band EQ for your local audio files. MIDI and Spotify bypass it. Preset files are .gaeq.").color(s.on_surface_var));
                ui.add_space(4.0);

                // ---- presets
                ui.horizontal_wrapped(|ui| {
                    for (i, p) in self.eq_builtin.iter().enumerate() {
                        if w::pill_button(ui, &self.icons, &s, None, &p.name, self.eq.name == p.name).clicked() {
                            acts.push(Act::EqPreset(i));
                        }
                    }
                });
                if !self.saved_eq.is_empty() {
                    ui.label(RichText::new("Your presets").size(13.0).color(s.on_surface_var));
                    ui.horizontal_wrapped(|ui| {
                        for (name, path) in &self.saved_eq {
                            if w::pill_button(ui, &self.icons, &s, Some(Ic::Heart), name, self.eq.name == *name).clicked() {
                                acts.push(Act::EqLoadSaved(path.clone()));
                            }
                        }
                    });
                }
                ui.add_space(6.0);

                // ---- response curve
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 130.0), Sense::hover());
                let p = ui.painter().clone();
                p.rect_filled(rect, cr(18.0), egui::Color32::from_black_alpha(70));
                let (fmin, fmax) = (20.0f32.ln(), 20_000.0f32.ln());
                let xf = |f: f32| rect.left() + 14.0 + (rect.width() - 28.0) * ((f.ln() - fmin) / (fmax - fmin));
                let yd = |db: f32| rect.center().y - (db / (RANGE_DB + 2.0)) * (rect.height() / 2.0 - 12.0);
                for db in [-12.0f32, -6.0, 0.0, 6.0, 12.0] {
                    let a = if db == 0.0 { 70 } else { 28 };
                    p.line_segment([pos2(rect.left() + 10.0, yd(db)), pos2(rect.right() - 10.0, yd(db))], Stroke::new(1.0_f32, s.ink(a)));
                    p.text(pos2(rect.left() + 12.0, yd(db) - 1.0), Align2::LEFT_BOTTOM, format!("{db:+.0}"), FontId::proportional(10.0), s.on_surface_var);
                }
                let mut prev: Option<egui::Pos2> = None;
                for k in 0..=120 {
                    let f = (fmin + (fmax - fmin) * (k as f32 / 120.0)).exp();
                    let db = eq::response_db(&self.eq.gains, if self.eq.enabled { self.eq.preamp } else { 0.0 }, f).clamp(-RANGE_DB - 2.0, RANGE_DB + 2.0);
                    let pt = pos2(xf(f), yd(db));
                    if let Some(pp) = prev {
                        p.line_segment([pp, pt], Stroke::new(2.5_f32, if self.eq.enabled { s.primary } else { s.on_surface_var }));
                    }
                    prev = Some(pt);
                }
                for i in 0..BANDS {
                    let g = self.eq.gains[i];
                    p.circle_filled(pos2(xf(FREQS[i]), yd(g)), 3.5, s.on_surface);
                }
                ui.add_space(8.0);

                // ---- sliders: preamp + 10 bands
                let cell = ((ui.available_width() - 10.0 * 10.0) / 11.0).clamp(40.0, 84.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    ui.vertical(|ui| {
                        ui.set_width(cell);
                        ui.vertical_centered(|ui| {
                            ui.label(RichText::new(format!("{:+.1}", self.eq.preamp)).size(12.5).color(s.on_surface));
                            if let Some(v) = w::vslider(ui, &s, self.eq.preamp, RANGE_DB, 150.0, cell) {
                                self.eq.preamp = v;
                                self.eq.name = "Custom".into();
                                self.eq_dirty = true;
                            }
                            ui.label(RichText::new("Preamp").size(12.0).color(s.primary));
                        });
                    });
                    for i in 0..BANDS {
                        ui.vertical(|ui| {
                            ui.set_width(cell);
                            ui.vertical_centered(|ui| {
                                ui.label(RichText::new(format!("{:+.1}", self.eq.gains[i])).size(12.5).color(s.on_surface));
                                if let Some(v) = w::vslider(ui, &s, self.eq.gains[i], RANGE_DB, 150.0, cell) {
                                    self.eq.gains[i] = v;
                                    self.eq.name = "Custom".into();
                                    self.eq_dirty = true;
                                }
                                ui.label(RichText::new(LABELS[i]).size(12.0).color(s.on_surface_var));
                            });
                        });
                    }
                });
                ui.label(RichText::new("Double-click a slider to reset it. dB shown above each band.").size(12.0).color(s.on_surface_var));
                ui.add_space(8.0);

                // ---- custom presets
                ui.separator();
                ui.label(RichText::new("Custom presets").size(18.0).strong().color(s.primary));
                ui.horizontal_wrapped(|ui| {
                    ui.add(TextEdit::singleline(&mut self.eq_name).hint_text("Preset name").desired_width(200.0));
                    if w::pill_button(ui, &self.icons, &s, Some(Ic::Plus), "Save preset", true).clicked() {
                        acts.push(Act::EqSave);
                    }
                    if w::pill_button(ui, &self.icons, &s, Some(Ic::Import), "Import .gaeq", false).clicked() {
                        acts.push(Act::EqImport);
                    }
                    if w::pill_button(ui, &self.icons, &s, Some(Ic::Export), "Export .gaeq", false).clicked() {
                        acts.push(Act::EqExport);
                    }
                    if w::pill_button(ui, &self.icons, &s, None, "Reset to flat", false).clicked() {
                        acts.push(Act::EqReset);
                    }
                    if let Some((_, path)) = self.saved_eq.iter().find(|(n, _)| *n == self.eq.name) {
                        if w::pill_button(ui, &self.icons, &s, Some(Ic::Trash), "Delete this preset", false).clicked() {
                            acts.push(Act::EqDelete(path.clone()));
                        }
                    }
                });
            });
        });
    }
}
