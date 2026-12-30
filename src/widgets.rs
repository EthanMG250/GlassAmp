//! Small custom-painted controls (flat, so they sit cleanly on top of glass surfaces).
use crate::icons::{Ic, Icons};
use crate::theme::Scheme;
use egui::{pos2, vec2, Align2, Color32, CursorIcon, FontId, Rect, Response, Sense, Stroke, StrokeKind, Ui};

pub fn icon_button(ui: &mut Ui, icons: &Icons, s: &Scheme, ic: Ic, d: f32, fill: Option<Color32>, fg: Color32) -> Response {
    let (rect, r) = ui.allocate_exact_size(vec2(d, d), Sense::click());
    let p = ui.painter();
    if let Some(f) = fill {
        p.circle_filled(rect.center(), d / 2.0, f);
        p.circle_stroke(rect.center(), d / 2.0, Stroke::new(1.0_f32, s.ink(60)));
    } else if r.hovered() {
        p.circle_filled(rect.center(), d / 2.0, s.ink(30));
    }
    icons.paint(p, ic, rect.center(), d * 0.5, fg);
    r.on_hover_cursor(CursorIcon::PointingHand)
}

/// Capsule button with optional icon.
pub fn pill_button(ui: &mut Ui, icons: &Icons, s: &Scheme, ic: Option<Ic>, label: &str, primary: bool) -> Response {
    let (bg, fg) = if primary { (s.primary, s.on_primary) } else { (s.ink(22), s.on_surface) };
    let g = ui.painter().layout_no_wrap(label.to_string(), FontId::proportional(14.0), fg);
    let icon_w = if ic.is_some() { 22.0 } else { 0.0 };
    let w = g.size().x + 32.0 + icon_w;
    let (rect, r) = ui.allocate_exact_size(vec2(w, 34.0), Sense::click());
    let p = ui.painter();
    p.rect_filled(rect, s.cr(17.0), bg);
    if r.hovered() {
        p.rect_filled(rect, s.cr(17.0), s.ink(24));
    }
    let mut x = rect.left() + 16.0;
    if let Some(ic) = ic {
        icons.paint(p, ic, pos2(x + 8.0, rect.center().y), 16.0, fg);
        x += icon_w;
    }
    p.galley(pos2(x, rect.center().y - g.size().y / 2.0), g, fg);
    r.on_hover_cursor(CursorIcon::PointingHand)
}

/// Segmented switch cell (Local | Spotify).
pub fn seg(ui: &mut Ui, icons: &Icons, s: &Scheme, ic: Ic, label: &str, sel: bool) -> Response {
    let (bg, fg) = if sel { (s.secondary_container, s.on_secondary_container) } else { (s.ink(12), s.on_surface_var) };
    let g = ui.painter().layout_no_wrap(label.to_string(), FontId::proportional(14.0), fg);
    let (rect, r) = ui.allocate_exact_size(vec2(g.size().x + 52.0, 32.0), Sense::click());
    let p = ui.painter();
    p.rect_filled(rect, s.cr(16.0), if r.hovered() && !sel { s.ink(26) } else { bg });
    p.rect_stroke(rect, s.cr(16.0), Stroke::new(1.0_f32, s.ink(34)), StrokeKind::Inside);
    icons.paint(p, ic, pos2(rect.left() + 20.0, rect.center().y), 16.0, fg);
    p.galley(pos2(rect.left() + 34.0, rect.center().y - g.size().y / 2.0), g, fg);
    r.on_hover_cursor(CursorIcon::PointingHand)
}

pub fn nav_item(ui: &mut Ui, icons: &Icons, s: &Scheme, ic: Ic, label: &str, sel: bool) -> Response {
    let w = ui.available_width().max(60.0);
    let (rect, r) = ui.allocate_exact_size(vec2(w, 62.0), Sense::click());
    let pill = Rect::from_center_size(pos2(rect.center().x, rect.top() + 17.0), vec2(58.0, 32.0));
    let p = ui.painter();
    if sel {
        p.rect_filled(pill, s.cr(16.0), s.secondary_container);
    } else if r.hovered() {
        p.rect_filled(pill, s.cr(16.0), s.ink(26));
    }
    let fg = if sel { s.on_secondary_container } else { s.on_surface_var };
    icons.paint(p, ic, pill.center(), 22.0, fg);
    p.text(pos2(rect.center().x, rect.top() + 45.0), Align2::CENTER_CENTER, label, FontId::proportional(12.5), fg);
    r.on_hover_cursor(CursorIcon::PointingHand)
}

/// MD3-style slider. Returns (fraction, is_final).
pub fn slider(ui: &mut Ui, s: &Scheme, frac: f32, width: f32) -> Option<(f32, bool)> {
    let (rect, r) = ui.allocate_exact_size(vec2(width, 22.0), Sense::click_and_drag());
    let p = ui.painter();
    let cy = rect.center().y;
    let (x0, x1) = (rect.left() + 8.0, rect.right() - 8.0);
    let f = frac.clamp(0.0, 1.0);
    let xh = x0 + (x1 - x0) * f;
    p.rect_filled(Rect::from_min_max(pos2(x0, cy - 3.0), pos2(x1, cy + 3.0)), egui::CornerRadius::same(3), s.ink(50));
    p.rect_filled(Rect::from_min_max(pos2(x0, cy - 3.0), pos2(xh, cy + 3.0)), egui::CornerRadius::same(3), s.primary);
    let big = r.dragged() || r.hovered();
    p.circle_filled(pos2(xh, cy), if big { 9.0 } else { 7.0 }, s.primary);
    let from_x = |x: f32| ((x - x0) / (x1 - x0)).clamp(0.0, 1.0);
    let r = r.on_hover_cursor(CursorIcon::PointingHand);
    if r.dragged() {
        if let Some(pp) = r.interact_pointer_pos() {
            return Some((from_x(pp.x), false));
        }
    }
    if r.drag_stopped() {
        return Some((f, true));
    }
    if r.clicked() {
        if let Some(pp) = r.interact_pointer_pos() {
            return Some((from_x(pp.x), true));
        }
    }
    None
}

/// List row: title, optional subtitle (omitted when absent), right-aligned text.
pub fn row(ui: &mut Ui, s: &Scheme, title: &str, sub: Option<&str>, right: &str, selected: bool, reserve_right: f32) -> Response {
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 54.0), Sense::click());
    let p = ui.painter().clone();
    if selected {
        p.rect_filled(rect, s.cr(16.0), s.secondary_container);
    } else if r.hovered() {
        p.rect_filled(rect, s.cr(16.0), s.ink(18));
    }
    let clip = Rect::from_min_max(rect.min + vec2(16.0, 0.0), pos2(rect.right() - reserve_right - 70.0, rect.bottom()));
    let pc = p.with_clip_rect(clip);
    let tc = if selected { s.on_secondary_container } else { s.on_surface };
    match sub {
        Some(sub) => {
            pc.text(pos2(clip.left(), rect.top() + 9.0), Align2::LEFT_TOP, title, FontId::proportional(15.0), tc);
            pc.text(pos2(clip.left(), rect.top() + 30.0), Align2::LEFT_TOP, sub, FontId::proportional(12.5), s.on_surface_var);
        }
        None => {
            pc.text(pos2(clip.left(), rect.center().y), Align2::LEFT_CENTER, title, FontId::proportional(15.0), tc);
        }
    }
    p.text(pos2(rect.right() - reserve_right - 12.0, rect.center().y), Align2::RIGHT_CENTER, right, FontId::proportional(13.0), s.on_surface_var);
    r.on_hover_cursor(CursorIcon::PointingHand)
}

pub fn menu_item(ui: &mut Ui, icons: &Icons, s: &Scheme, ic: Ic, label: &str, danger: bool) -> Response {
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width().max(210.0), 34.0), Sense::click());
    let p = ui.painter();
    if r.hovered() {
        p.rect_filled(rect, s.cr(12.0), s.ink(28));
    }
    let fg = if danger { Color32::from_rgb(255, 120, 120) } else { s.on_surface };
    icons.paint(p, ic, pos2(rect.left() + 18.0, rect.center().y), 16.0, fg);
    p.text(pos2(rect.left() + 38.0, rect.center().y), Align2::LEFT_CENTER, label, FontId::proportional(14.0), fg);
    r.on_hover_cursor(CursorIcon::PointingHand)
}

/// A small section title in a menu, lined up with the items' icons.
pub fn menu_heading(ui: &mut Ui, s: &Scheme, text: &str) {
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        ui.label(egui::RichText::new(text).size(12.0).color(s.on_surface_var));
    });
}

/// Grey text in a menu, lined up with the items' labels.
pub fn menu_note(ui: &mut Ui, s: &Scheme, text: &str) {
    ui.horizontal(|ui| {
        ui.add_space(38.0);
        ui.label(egui::RichText::new(text).size(12.5).color(s.on_surface_var));
    });
    ui.add_space(2.0);
}

/// Vertical dB slider for the equalizer. Double-click resets to 0. Returns the new value.
pub fn vslider(ui: &mut Ui, s: &Scheme, v: f32, range: f32, h: f32, cell_w: f32) -> Option<f32> {
    let (rect, r) = ui.allocate_exact_size(vec2(cell_w, h), Sense::click_and_drag());
    let p = ui.painter();
    let cx = rect.center().x;
    let (y0, y1) = (rect.top() + 10.0, rect.bottom() - 10.0);
    let t = ((range - v) / (2.0 * range)).clamp(0.0, 1.0);
    let yh = y0 + (y1 - y0) * t;
    let ymid = (y0 + y1) / 2.0;
    p.rect_filled(Rect::from_min_max(pos2(cx - 3.0, y0), pos2(cx + 3.0, y1)), egui::CornerRadius::same(3), s.ink(50));
    p.line_segment([pos2(cx - 11.0, ymid), pos2(cx + 11.0, ymid)], Stroke::new(1.0_f32, s.ink(80)));
    let (ya, yb) = if yh < ymid { (yh, ymid) } else { (ymid, yh) };
    p.rect_filled(Rect::from_min_max(pos2(cx - 3.0, ya), pos2(cx + 3.0, yb)), egui::CornerRadius::same(3), s.primary);
    let big = r.dragged() || r.hovered();
    p.circle_filled(pos2(cx, yh), if big { 10.0 } else { 8.0 }, s.primary);
    let r = r.on_hover_cursor(CursorIcon::ResizeVertical);
    let from_y = |y: f32| {
        let t = ((y - y0) / (y1 - y0)).clamp(0.0, 1.0);
        ((range - 2.0 * range * t) * 2.0).round() / 2.0
    };
    if r.double_clicked() {
        return Some(0.0);
    }
    if r.dragged() || r.clicked() {
        if let Some(pp) = r.interact_pointer_pos() {
            return Some(from_y(pp.y));
        }
    }
    None
}
