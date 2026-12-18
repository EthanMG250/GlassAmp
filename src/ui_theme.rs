//! Appearance page: every part of the theme (.gat) is editable here and applies live.
use crate::app::*;
use crate::icons::Ic;
use crate::skin::{presets, BtnStyle, Fit, Rgba};
use crate::theme::{self, col, Kind};
use crate::widgets as w;
use egui::{CollapsingHeader, Color32, ComboBox, RichText, ScrollArea, Slider, TextEdit, Ui};
use std::path::{Path, PathBuf};

fn color_row(ui: &mut Ui, label: &str, v: &mut Rgba) -> bool {
    let mut c = Color32::from_rgba_unmultiplied(v[0], v[1], v[2], v[3]);
    let mut ch = false;
    ui.horizontal(|ui| {
        if ui.color_edit_button_srgba(&mut c).changed() {
            *v = c.to_srgba_unmultiplied();
            ch = true;
        }
        ui.label(label);
    });
    ch
}

fn opt_color_row(ui: &mut Ui, label: &str, v: &mut Option<Rgba>, auto: Color32) -> bool {
    let mut c = v.map(col).unwrap_or(auto);
    let mut ch = false;
    ui.horizontal(|ui| {
        if ui.color_edit_button_srgba(&mut c).changed() {
            *v = Some(c.to_srgba_unmultiplied());
            ch = true;
        }
        ui.label(label);
        if v.is_some() && ui.small_button("auto").clicked() {
            *v = None;
            ch = true;
        }
    });
    ch
}

fn font_combo(ui: &mut Ui, id: &str, cur: &mut Option<String>, list: &[(String, PathBuf)]) -> bool {
    let mut ch = false;
    let label = cur
        .as_ref()
        .map(|p| Path::new(p).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default())
        .unwrap_or_else(|| "Default".into());
    ComboBox::from_id_salt(id).selected_text(label).width(260.0).show_ui(ui, |ui| {
        if ui.selectable_label(cur.is_none(), "Default").clicked() {
            *cur = None;
            ch = true;
        }
        for (n, p) in list {
            let ps = p.to_string_lossy().to_string();
            if ui.selectable_label(cur.as_deref() == Some(ps.as_str()), n).clicked() {
                *cur = Some(ps);
                ch = true;
            }
        }
    });
    ch
}

impl App {
    pub fn page_appearance(&mut self, ui: &mut Ui, acts: &mut Vec<Act>) {
        let s = self.scheme;
        theme::surface(ui, &s, Kind::Panel, 28.0, 20, |ui| {
            ui.set_min_size(ui.available_size());
            ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                let (mut ch, mut fonts) = (false, false);
                ui.label(RichText::new("Appearance").size(26.0).strong());
                ui.label(RichText::new("Everything below is stored in the theme (.gat) and applies live.").color(s.on_surface_var));

                CollapsingHeader::new("Themes (.gat)").default_open(true).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Presets:");
                        for (i, p) in presets().iter().enumerate() {
                            if w::pill_button(ui, &self.icons, &s, None, &p.name, false).clicked() {
                                acts.push(Act::ThemePreset(i));
                            }
                        }
                    });
                    for (name, path) in &self.saved_themes {
                        ui.horizontal(|ui| {
                            ui.label(name);
                            if w::pill_button(ui, &self.icons, &s, None, "Load", false).clicked() {
                                acts.push(Act::ThemeLoad(path.clone()));
                            }
                            if w::pill_button(ui, &self.icons, &s, Some(Ic::Trash), "Delete", false).clicked() {
                                acts.push(Act::ThemeDelete(path.clone()));
                            }
                        });
                    }
                    ui.horizontal(|ui| {
                        ui.label("Name");
                        ui.add(TextEdit::singleline(&mut self.theme.name).desired_width(240.0));
                    });
                    ui.checkbox(&mut self.embed_bg, "Embed the background image inside the .gat (one shareable file)");
                    ui.horizontal_wrapped(|ui| {
                        if w::pill_button(ui, &self.icons, &s, None, "Save theme", true).clicked() {
                            acts.push(Act::ThemeSave);
                        }
                        if w::pill_button(ui, &self.icons, &s, Some(Ic::Import), "Import .gat", false).clicked() {
                            acts.push(Act::ThemeImport);
                        }
                        if w::pill_button(ui, &self.icons, &s, Some(Ic::Export), "Export .gat", false).clicked() {
                            acts.push(Act::ThemeExport);
                        }
                    });
                });

                CollapsingHeader::new("Style & colours").default_open(true).show(ui, |ui| {
                    ch |= ui.checkbox(&mut self.theme.glass, "Liquid glass  (on = “GlassAmp”, off = just “Amp”)").changed();
                    ch |= ui.checkbox(&mut self.theme.light, "Light mode (dark text on light surfaces)").changed();
                    ch |= ui.checkbox(&mut self.theme.accent_from_cover, "Accent colour follows the cover art").changed();
                    ch |= ui.add(Slider::new(&mut self.theme.accent_hue, 0.0..=360.0).text("Accent hue (fallback / fixed)")).changed();
                    ui.separator();
                    ch |= color_row(ui, "Text", &mut self.theme.text);
                    ch |= color_row(ui, "Secondary text", &mut self.theme.text_dim);
                    ch |= color_row(ui, "Hover overlay (ink)", &mut self.theme.ink);
                    ch |= color_row(ui, "Window / backdrop base colour", &mut self.theme.bg);
                    ch |= color_row(ui, "Panel colour when glass is off", &mut self.theme.solid);
                    ui.separator();
                    ui.label(RichText::new("Accent roles (auto = Material 3 from the accent hue)").color(s.on_surface_var));
                    ch |= opt_color_row(ui, "Primary", &mut self.theme.primary, s.primary);
                    ch |= opt_color_row(ui, "On primary", &mut self.theme.on_primary, s.on_primary);
                    ch |= opt_color_row(ui, "Container", &mut self.theme.container, s.container);
                    ch |= opt_color_row(ui, "On container", &mut self.theme.on_container, s.on_container);
                    ch |= opt_color_row(ui, "Selection fill", &mut self.theme.secondary_container, s.secondary_container);
                    ch |= opt_color_row(ui, "Selection text", &mut self.theme.on_secondary_container, s.on_secondary_container);
                });

                CollapsingHeader::new("Liquid glass material").default_open(true).show(ui, |ui| {
                    ch |= color_row(ui, "Tint (alpha = amount)", &mut self.theme.glass_tint);
                    ch |= ui.add(Slider::new(&mut self.theme.glass_blur, 0.0..=40.0).text("Frost (blur)")).changed();
                    ch |= ui.add(Slider::new(&mut self.theme.glass_refraction, 0.0..=50.0).text("Refraction (lens strength)")).changed();
                    ch |= ui.add(Slider::new(&mut self.theme.glass_edge, 2.0..=60.0).text("Lens width")).changed();
                    ch |= ui.add(Slider::new(&mut self.theme.glass_chromatic, 0.0..=1.0).text("Chromatic aberration")).changed();
                    ch |= ui.add(Slider::new(&mut self.theme.glass_brightness, 0.5..=1.5).text("Brightness")).changed();
                    ch |= ui.add(Slider::new(&mut self.theme.glass_saturation, 0.0..=2.0).text("Saturation")).changed();
                    ch |= ui.add(Slider::new(&mut self.theme.specular, 0.0..=1.0).text("Specular highlight")).changed();
                    ch |= ui.add(Slider::new(&mut self.theme.glass_border, 0.0..=1.0).text("Edge light")).changed();
                    ch |= ui.add(Slider::new(&mut self.theme.glass_shadow, 0.0..=1.0).text("Shadow")).changed();
                });

                CollapsingHeader::new("What the glass refracts").show(ui, |ui| {
                    ch |= ui.add(Slider::new(&mut self.theme.glow, 0.0..=2.0).text("Colour glows")).changed();
                    ch |= ui.checkbox(&mut self.theme.cover_backdrop, "Use the blurred cover art as backdrop").changed();
                    ch |= ui.add(Slider::new(&mut self.theme.cover_backdrop_strength, 0.0..=1.0).text("Cover backdrop strength")).changed();
                    ui.label(RichText::new("A wallpaper (below) replaces the cover backdrop.").color(s.on_surface_var).size(12.5));
                });

                CollapsingHeader::new("Shape & layout").show(ui, |ui| {
                    ch |= ui.add(Slider::new(&mut self.theme.radius_scale, 0.0..=1.8).text("Corner roundness")).changed();
                    ch |= ui.add(Slider::new(&mut self.theme.ui_scale, 0.7..=1.8).text("UI scale")).changed();
                    ch |= ui.add(Slider::new(&mut self.theme.player_h, 90.0..=170.0).text("Player bar height")).changed();
                    ch |= ui.add(Slider::new(&mut self.theme.nav_w, 70.0..=140.0).text("Navigation rail width")).changed();
                });

                CollapsingHeader::new("Fonts").show(ui, |ui| {
                    ui.label("Interface font");
                    ui.horizontal(|ui| {
                        fonts |= font_combo(ui, "ui_font", &mut self.theme.font_path, &self.font_list);
                        if w::pill_button(ui, &self.icons, &s, Some(Ic::Folder), "Browse", false).clicked() {
                            acts.push(Act::PickFont(false));
                        }
                    });
                    ui.label("Title bar font");
                    ui.horizontal(|ui| {
                        fonts |= font_combo(ui, "title_font", &mut self.theme.title_font_path, &self.font_list);
                        if w::pill_button(ui, &self.icons, &s, Some(Ic::Folder), "Browse", false).clicked() {
                            acts.push(Act::PickFont(true));
                        }
                    });
                    ui.label(RichText::new("Any installed .ttf/.otf, or browse for one. Cyrillic/CJK need a font that has those glyphs.").color(s.on_surface_var).size(12.5));
                });

                CollapsingHeader::new("Title bar & window buttons").show(ui, |ui| {
                    let tb = &mut self.theme.tb;
                    ch |= ui.add(Slider::new(&mut tb.height, 28.0..=90.0).text("Height")).changed();
                    ch |= color_row(ui, "Bar colour (alpha 0 = transparent)", &mut tb.bg);
                    ch |= ui.add(Slider::new(&mut tb.rounding, 0.0..=40.0).text("Bar corner radius")).changed();
                    ch |= ui.checkbox(&mut tb.line, "Bottom line").changed();
                    ch |= ui.checkbox(&mut tb.show_logo, "Show logo").changed();
                    ch |= ui.checkbox(&mut tb.show_title, "Show title").changed();
                    ui.horizontal(|ui| {
                        ui.label("Custom title (empty = GlassAmp / Amp)");
                        ch |= ui.add(TextEdit::singleline(&mut tb.custom_title).desired_width(200.0)).changed();
                    });
                    ch |= color_row(ui, "Title colour", &mut tb.text);
                    ch |= ui.checkbox(&mut tb.controls_left, "Window buttons on the left").changed();
                    ui.horizontal(|ui| {
                        ui.label("Button style");
                        ch |= ui.selectable_value(&mut tb.style, BtnStyle::Glyphs, "Icons").changed();
                        ch |= ui.selectable_value(&mut tb.style, BtnStyle::Dots, "Dots").changed();
                        ch |= ui.selectable_value(&mut tb.style, BtnStyle::Pills, "Pills").changed();
                    });
                    ch |= ui.add(Slider::new(&mut tb.btn_size, 10.0..=30.0).text("Button size")).changed();
                    ch |= color_row(ui, "Icon colour", &mut tb.btn_color);
                    ch |= color_row(ui, "Minimise colour", &mut tb.min_color);
                    ch |= color_row(ui, "Maximise colour", &mut tb.max_color);
                    ch |= color_row(ui, "Close colour", &mut tb.close_color);
                });

                CollapsingHeader::new("Wallpaper").show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if w::pill_button(ui, &self.icons, &s, Some(Ic::Folder), "Choose image", true).clicked() {
                            acts.push(Act::PickBg);
                        }
                        if w::pill_button(ui, &self.icons, &s, Some(Ic::Trash), "Remove", false).clicked() {
                            acts.push(Act::ClearBg);
                        }
                    });
                    let n = if self.theme.bg_image.embedded.is_some() { "(embedded)".to_string() } else { self.theme.bg_image.path.clone().unwrap_or_else(|| "none".into()) };
                    ui.label(RichText::new(n).color(s.on_surface_var).size(12.5));
                    let bi = &mut self.theme.bg_image;
                    ui.horizontal(|ui| {
                        ui.label("Fit");
                        ch |= ui.selectable_value(&mut bi.fit, Fit::Cover, "Cover").changed();
                        ch |= ui.selectable_value(&mut bi.fit, Fit::Contain, "Contain").changed();
                        ch |= ui.selectable_value(&mut bi.fit, Fit::Stretch, "Stretch").changed();
                    });
                    ch |= ui.add(Slider::new(&mut bi.opacity, 0.0..=1.0).text("Opacity")).changed();
                    ch |= ui.add(Slider::new(&mut bi.blur, 0.0..=40.0).text("Blur")).changed();
                    ch |= color_row(ui, "Dim overlay (alpha = strength)", &mut bi.dim);
                });

                if ch || fonts {
                    self.theme_dirty = true;
                }
                if fonts {
                    self.fonts_dirty = true;
                }
            });
        });
    }
}
