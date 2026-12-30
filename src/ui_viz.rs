//! Visualizers: nine styles (bars, mirror, glass bars, wave, radial, glass orb, blocks, waveform, seismograph), update loop and settings.
use crate::app::*;
use crate::theme::{cr, hsl, Scheme};
use crate::widgets as w;
use egui::{pos2, vec2, Color32, ComboBox, Context, Rect, RichText, Sense, Slider, Stroke, StrokeKind, Ui};
use std::sync::atomic::Ordering::Relaxed;

pub const STYLES: [&str; 9] = ["Bars", "Mirror", "Glass bars", "Wave", "Radial", "Glass orb", "Blocks", "Waveform", "Seismograph"];
pub const FPS: [u16; 7] = [24, 30, 50, 60, 72, 90, 120];
pub const COLORS: [&str; 4] = ["Accent", "Rainbow", "Sunset", "Ocean"];

fn mixc(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t.clamp(0.0, 1.0)) as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}
fn tone(mode: u8, t: f32, s: &Scheme) -> Color32 {
    match mode {
        1 => hsl(t * 300.0, 0.85, 0.62),
        2 => hsl(8.0 + t * 52.0, 0.92, 0.60),
        3 => hsl(175.0 + t * 85.0, 0.85, 0.62),
        _ => mixc(s.primary, s.on_container, t * 0.8),
    }
}
fn alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}
fn avg(v: &[f32]) -> f32 {
    if v.is_empty() {
        0.0
    } else {
        v.iter().sum::<f32>() / v.len() as f32
    }
}

impl App {
    /// Is any visualizer currently on screen? (the audio tap and the FFT only run when it is)
    pub fn viz_wanted(&self) -> bool {
        if !self.cfg.viz_enabled || self.mode != Mode::Local || self.current.is_none() {
            return false;
        }
        if self.mini {
            return self.cfg.viz_mini;
        }
        (self.page == Page::Now && self.cfg.viz_now) || self.cfg.viz_player_bar || self.page == Page::Settings
    }

    pub fn update_viz(&mut self, ctx: &Context) {
        let want = self.viz_wanted();
        if let Some(e) = &self.engine {
            e.viz_tap().enabled.store(want && self.score.is_none(), Relaxed);
        }
        if !want {
            return;
        }
        let dt = ctx.input(|i| i.stable_dt).clamp(0.001, 0.1);
        let playing = self.display().map_or(false, |d| d.playing);
        let nb = self.cfg.viz_bars.clamp(8, 160) as usize;
        let (gain, sm) = (self.cfg.viz_gain, self.cfg.viz_smooth);
        let pos = self.position();
        if let Some(sc) = self.score.clone() {
            self.viz.update_midi(&sc, pos, playing, nb, gain, sm, dt);
        } else if let Some(tap) = self.engine.as_ref().map(|e| e.viz_tap()) {
            self.viz.update_pcm(&tap, playing, nb, gain, sm, dt);
        }
    }

    /// Paints the current style into `rect`. `k` scales opacity (1.0 = full, ~0.3 = background).
    pub fn draw_viz(&self, ui: &mut Ui, rect: Rect, style: u8, k: f32) {
        let s = self.scheme;
        let v = &self.viz;
        let n = v.bars.len();
        if n == 0 || rect.width() < 8.0 || rect.height() < 8.0 {
            return;
        }
        let p = ui.painter_at(rect);
        let mode = self.cfg.viz_color;
        let peaks = self.cfg.viz_peaks;
        let t = ui.input(|i| i.time) as f32;
        let a = |x: f32| (x * k).clamp(0.0, 255.0) as u8;
        let (w, h) = (rect.width(), rect.height());
        let nf = n as f32;
        match style {
            0 => {
                let gap = (w / nf * 0.22).max(1.0);
                let bw = ((w - gap * (nf - 1.0)) / nf).max(1.0);
                for i in 0..n {
                    let x = rect.left() + i as f32 * (bw + gap);
                    let hh = (v.bars[i] * h).max(2.0);
                    let r = Rect::from_min_max(pos2(x, rect.bottom() - hh), pos2(x + bw, rect.bottom()));
                    p.rect_filled(r, cr(bw * 0.3), alpha(tone(mode, i as f32 / nf, &s), a(235.0)));
                    if peaks {
                        let ph = (v.peaks[i] * h).max(2.0);
                        p.rect_filled(Rect::from_min_size(pos2(x, rect.bottom() - ph - 5.0), vec2(bw, 3.0)), cr(1.5), Color32::from_white_alpha(a(190.0)));
                    }
                }
            }
            1 => {
                let gap = (w / nf * 0.22).max(1.0);
                let bw = ((w - gap * (nf - 1.0)) / nf).max(1.0);
                let cy = rect.center().y;
                for i in 0..n {
                    let x = rect.left() + i as f32 * (bw + gap);
                    let hh = (v.bars[i] * h * 0.5).max(1.5);
                    let c = tone(mode, i as f32 / nf, &s);
                    p.rect_filled(Rect::from_min_max(pos2(x, cy - hh), pos2(x + bw, cy)), cr(bw * 0.3), alpha(c, a(235.0)));
                    p.rect_filled(Rect::from_min_max(pos2(x, cy), pos2(x + bw, cy + hh)), cr(bw * 0.3), alpha(c, a(120.0)));
                }
                p.line_segment([pos2(rect.left(), cy), pos2(rect.right(), cy)], Stroke::new(1.0_f32, Color32::from_white_alpha(a(60.0))));
            }
            2 => {
                // translucent glass tubes that fill up
                let gap = (w / nf * 0.3).max(2.0);
                let bw = ((w - gap * (nf - 1.0)) / nf).max(2.0);
                let rad = cr(bw * 0.5);
                for i in 0..n {
                    let x = rect.left() + i as f32 * (bw + gap);
                    let c = tone(mode, i as f32 / nf, &s);
                    p.rect_filled(Rect::from_min_max(pos2(x, rect.top()), pos2(x + bw, rect.bottom())), rad, s.ink(a(14.0)));
                    let hh = (v.bars[i] * h).max(bw);
                    let r = Rect::from_min_max(pos2(x, rect.bottom() - hh), pos2(x + bw, rect.bottom()));
                    p.rect_filled(r.expand(3.0), cr(bw * 0.8), alpha(c, a(26.0)));
                    p.rect_filled(r, rad, alpha(c, a(120.0)));
                    if hh > bw * 1.6 {
                        let sx = x + bw * 0.18;
                        p.rect_filled(Rect::from_min_max(pos2(sx, r.top() + bw * 0.4), pos2(sx + (bw * 0.2).max(1.5), r.bottom() - bw * 0.4)), cr(bw * 0.1), Color32::from_white_alpha(a(75.0)));
                    }
                    p.rect_stroke(r, rad, Stroke::new(1.0_f32, Color32::from_white_alpha(a(125.0))), StrokeKind::Inside);
                    p.circle_filled(pos2(x + bw * 0.5, r.top() + bw * 0.5), bw * 0.22, Color32::from_white_alpha(a(170.0)));
                    if peaks {
                        let ph = (v.peaks[i] * h).max(bw);
                        p.circle_stroke(pos2(x + bw * 0.5, rect.bottom() - ph - bw * 0.7), bw * 0.28, Stroke::new(1.5_f32, Color32::from_white_alpha(a(190.0))));
                    }
                }
            }
            3 => {
                // glass tube oscilloscope: glow + body + bright core
                let m = v.wave.len();
                if m > 1 {
                    let cy = rect.center().y;
                    let amp = h * 0.42;
                    let pt = |i: usize| pos2(rect.left() + w * i as f32 / (m - 1) as f32, cy - v.wave[i] * amp);
                    for (width, op) in [(11.0_f32, 22.0_f32), (5.0, 120.0), (1.6, 235.0)] {
                        for i in 0..m - 1 {
                            let c = if width < 2.0 { Color32::WHITE } else { tone(mode, i as f32 / m as f32, &s) };
                            p.line_segment([pt(i), pt(i + 1)], Stroke::new(width, alpha(c, a(op))));
                        }
                    }
                }
            }
            4 => {
                let c = rect.center();
                let rm = w.min(h) * 0.5;
                let r0 = rm * 0.34;
                let width = ((std::f32::consts::TAU * r0 / nf) * 0.62).clamp(2.0, 9.0);
                let bass = avg(&v.bars[..(n / 6).max(1).min(n)]);
                let rr = r0 * (0.92 + 0.1 * bass);
                p.circle_filled(c, rr, s.ink(a(22.0)));
                p.circle_stroke(c, rr, Stroke::new(2.0_f32, alpha(s.primary, a(160.0))));
                for i in 0..n {
                    let kf = i as f32 / nf;
                    let m = if kf < 0.5 { kf * 2.0 } else { (1.0 - kf) * 2.0 };
                    let idx = ((m * (nf - 1.0)) as usize).min(n - 1);
                    let ang = kf * std::f32::consts::TAU + t * 0.12 - std::f32::consts::FRAC_PI_2;
                    let (sn, cs) = ang.sin_cos();
                    let len = (rm * 0.62 * v.bars[idx]).max(2.0);
                    let from = pos2(c.x + cs * (r0 + 4.0), c.y + sn * (r0 + 4.0));
                    let to = pos2(c.x + cs * (r0 + 4.0 + len), c.y + sn * (r0 + 4.0 + len));
                    p.line_segment([from, to], Stroke::new(width, alpha(tone(mode, m, &s), a(230.0))));
                }
            }
            6 => {
                // LED blocks: each bar is a stack of cells, peak cell held on top
                let gap = (w / nf * 0.22).max(1.0);
                let bw = ((w - gap * (nf - 1.0)) / nf).max(1.0);
                let cell = (bw * 0.55).clamp(3.0, 9.0);
                let cgap = (cell * 0.35).max(1.0);
                let rows = ((h + cgap) / (cell + cgap)).floor().max(1.0) as usize;
                for i in 0..n {
                    let x = rect.left() + i as f32 * (bw + gap);
                    let lit = (v.bars[i] * rows as f32).round() as usize;
                    let c = tone(mode, i as f32 / nf, &s);
                    for r in 0..rows {
                        let y = rect.bottom() - (r + 1) as f32 * (cell + cgap) + cgap;
                        let cr_ = Rect::from_min_size(pos2(x, y), vec2(bw, cell));
                        if r < lit {
                            let heat = r as f32 / rows as f32;
                            p.rect_filled(cr_, cr(1.5), alpha(mixc(c, Color32::WHITE, heat * 0.35), a(235.0)));
                        } else {
                            p.rect_filled(cr_, cr(1.5), s.ink(a(14.0)));
                        }
                    }
                    if peaks {
                        let pr = ((v.peaks[i] * rows as f32).round() as usize).min(rows.saturating_sub(1));
                        if pr >= lit && pr > 0 {
                            let y = rect.bottom() - (pr + 1) as f32 * (cell + cgap) + cgap;
                            p.rect_filled(Rect::from_min_size(pos2(x, y), vec2(bw, cell)), cr(1.5), Color32::from_white_alpha(a(190.0)));
                        }
                    }
                }
            }
            7 => {
                // filled min/max waveform of the last few hundred milliseconds
                let m = v.env.len();
                if m > 1 {
                    let cy = rect.center().y;
                    let amp = h * 0.46;
                    let step = w / (m - 1) as f32;
                    for i in 0..m {
                        let (lo, hi) = v.env[i];
                        let x = rect.left() + i as f32 * step;
                        let c = tone(mode, i as f32 / m as f32, &s);
                        let top = cy - hi.max(0.004) * amp;
                        let bot = cy - lo.min(-0.004) * amp;
                        p.line_segment([pos2(x, top), pos2(x, bot)], Stroke::new((step * 0.7).max(1.0), alpha(c, a(200.0))));
                    }
                    p.line_segment([pos2(rect.left(), cy), pos2(rect.right(), cy)], Stroke::new(1.0_f32, Color32::from_white_alpha(a(50.0))));
                }
            }
            8 => {
                // seismograph: scrolling pen trace of loudness, with a faint grid
                let m = v.seis.len();
                if m > 1 {
                    let cy = rect.center().y;
                    let amp = h * 0.46;
                    for g in 1..4 {
                        let y = rect.top() + h * g as f32 / 4.0;
                        p.line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], Stroke::new(1.0_f32, s.ink(a(16.0))));
                    }
                    let pt = |i: usize| pos2(rect.left() + w * i as f32 / (m - 1) as f32, cy - v.seis[i] * amp);
                    for (width, op) in [(5.0_f32, 40.0_f32), (1.6, 235.0)] {
                        for i in 0..m - 1 {
                            let c = tone(mode, i as f32 / m as f32, &s);
                            p.line_segment([pt(i), pt(i + 1)], Stroke::new(width, alpha(c, a(op))));
                        }
                    }
                    let tip = pt(m - 1);
                    p.circle_filled(tip, 3.5, Color32::from_white_alpha(a(220.0)));
                }
            }
            _ => {
                // glass orb: three rings answering bass / mids / highs, with specular highlights
                let c = rect.center();
                let rm = w.min(h) * 0.5;
                let third = (n / 3).max(1);
                let bass = avg(&v.bars[..third.min(n)]);
                let mid = avg(&v.bars[third.min(n)..(2 * third).min(n)]);
                let high = avg(&v.bars[(2 * third).min(n)..]);
                let r = rm * 0.30;
                for i in 0..6 {
                    p.circle_filled(c, r * (1.0 + 0.25 * i as f32) * (1.0 + 0.35 * bass), alpha(s.primary, a(10.0)));
                }
                p.circle_filled(c, r * (1.0 + 0.3 * bass), alpha(tone(mode, 0.2, &s), a(70.0)));
                p.circle_stroke(c, r * (1.0 + 0.3 * bass), Stroke::new(2.0 + 6.0 * bass, Color32::from_white_alpha(a(120.0))));
                p.circle_stroke(c, r * 1.55 * (1.0 + 0.25 * mid), Stroke::new(1.5 + 4.0 * mid, alpha(tone(mode, 0.5, &s), a(170.0))));
                p.circle_stroke(c, r * 2.05 * (1.0 + 0.2 * high), Stroke::new(1.0 + 3.0 * high, alpha(tone(mode, 0.85, &s), a(150.0))));
                p.circle_filled(pos2(c.x - r * 0.34, c.y - r * 0.4), r * 0.2, Color32::from_white_alpha(a(95.0)));
                p.circle_filled(pos2(c.x - r * 0.34, c.y - r * 0.4), r * 0.1, Color32::from_white_alpha(a(170.0)));
            }
        }
    }

    /// Settings -> Visualizers.
    pub fn viz_settings_ui(&mut self, ui: &mut Ui, s: &Scheme) {
        ui.label(RichText::new("Visualizers").size(18.0).strong().color(s.primary));
        ui.label(RichText::new("Off by default. Spectrum and wave visualizers for local audio files; for MIDI they are drawn from the notes. Not available in Spotify or Cider mode (their audio can't be tapped).").color(s.on_surface_var));
        let mut ch = false;
        ch |= ui.checkbox(&mut self.cfg.viz_enabled, "Enable visualizers").changed();
        if self.cfg.viz_enabled {
            ui.horizontal_wrapped(|ui| {
                ui.label("Style");
                for (i, name) in STYLES.iter().enumerate() {
                    if w::pill_button(ui, &self.icons, s, None, name, self.cfg.viz_style as usize == i).clicked() {
                        self.cfg.viz_style = i as u8;
                        ch = true;
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.label("Colours");
                ComboBox::from_id_salt("viz_color").selected_text(COLORS[(self.cfg.viz_color as usize).min(3)]).show_ui(ui, |ui| {
                    for (i, name) in COLORS.iter().enumerate() {
                        ch |= ui.selectable_value(&mut self.cfg.viz_color, i as u8, *name).changed();
                    }
                });
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Frame rate");
                for f in FPS {
                    if w::pill_button(ui, &self.icons, s, None, &format!("{f} fps"), self.cfg.viz_fps == f).clicked() {
                        self.cfg.viz_fps = f;
                        ch = true;
                    }
                }
            });
            ch |= ui.add(Slider::new(&mut self.cfg.viz_bars, 16..=128).text("Bars")).changed();
            ch |= ui.add(Slider::new(&mut self.cfg.viz_gain, -12.0..=18.0).text("Sensitivity (dB)")).changed();
            ch |= ui.add(Slider::new(&mut self.cfg.viz_smooth, 0.0..=1.0).text("Smoothness")).changed();
            ch |= ui.checkbox(&mut self.cfg.viz_peaks, "Peak caps (Bars, Glass bars, Blocks)").changed();
            ui.label("Show it:");
            ch |= ui.checkbox(&mut self.cfg.viz_now, "on the Now playing page").changed();
            ch |= ui.checkbox(&mut self.cfg.viz_player_bar, "behind the player bar").changed();
            ch |= ui.checkbox(&mut self.cfg.viz_mini, "in mini mode").changed();
            // live preview
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 120.0), Sense::hover());
            ui.painter().rect_filled(rect, cr(18.0), Color32::from_black_alpha(80));
            if self.viz_wanted() {
                self.draw_viz(ui, rect.shrink(8.0), self.cfg.viz_style, 1.0);
            } else {
                ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "Play a local song to see the preview", egui::FontId::proportional(14.0), s.on_surface_var);
            }
        }
        if ch {
            self.cfg.save();
        }
    }
}
