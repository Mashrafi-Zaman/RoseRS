//! Layout pieces shared by every page: cards, rows, choice pills, tiles, gauges.

use std::f32::consts::PI;
use std::hash::Hash;

use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, FontId, Layout, Pos2, Rect, Rounding, Sense, Shape,
    Stroke, Ui, Vec2,
};

use super::icons::{arc, paint, Icon};
use super::*;

pub const GAP: f32 = 12.0;
const PAD: f32 = 16.0;

fn frame() -> egui::Frame {
    m3_card_frame(PAD)
}

/// A full-width card.
pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let w = ui.available_width();
    let r = frame().show(ui, |ui| {
        ui.set_width(w - PAD * 2.0);
        add(ui)
    });
    ui.add_space(GAP - ui.spacing().item_spacing.y);
    r.inner
}

/// Two cards side by side that always end at the same height.
pub fn pair(
    ui: &mut Ui,
    key: impl Hash,
    left: impl FnOnce(&mut Ui),
    right: impl FnOnce(&mut Ui),
) {
    let w = ((ui.available_width() - GAP) / 2.0).floor();
    let id = ui.id().with(key).with(w as i32);
    let known: Option<f32> = ui.data(|d| d.get_temp(id));
    let mut tallest = 0.0f32;
    let mut column = |ui: &mut Ui, n: u8, add: Box<dyn FnOnce(&mut Ui) + '_>| {
        let b = egui::UiBuilder::new().id_salt(n).layout(Layout::top_down(Align::Min));
        ui.scope_builder(b, |ui| {
            ui.set_width(w);
            frame().show(ui, |ui| {
                ui.set_width(w - PAD * 2.0);
                let h = ui.scope(add).response.rect.height();
                tallest = tallest.max(h);
                if let Some(k) = known {
                    if k > h {
                        ui.add_space(k - h - ui.spacing().item_spacing.y);
                    }
                }
            });
        });
    };
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        column(ui, 0, Box::new(left));
        column(ui, 1, Box::new(right));
    });
    if known != Some(tallest) {
        ui.data_mut(|d| d.insert_temp(id, tallest));
        ui.ctx().request_repaint();
    }
    ui.add_space(GAP - ui.spacing().item_spacing.y);
}

/// Card heading with an icon.
pub fn section(ui: &mut Ui, icon: Icon, title: &str, sub: &str) {
    section_beside(ui, icon, title, sub, 0.0);
}

/// Leaves `keep` points free on the right.
fn section_beside(ui: &mut Ui, icon: Icon, title: &str, sub: &str, keep: f32) {
    let p = palette();
    let w = ui.available_width() - keep;
    let t = ui.painter().layout(title.to_owned(), font_bold(14.5), p.on_surface, w - 46.0);
    let s = (!sub.is_empty())
        .then(|| ui.painter().layout(sub.to_owned(), font_regular(11.8), p.on_surface_variant, w - 46.0));
    let th = t.size().y + s.as_ref().map_or(0.0, |s| s.size().y + 2.0);
    let (r, _) = ui.allocate_exact_size(vec2(w, th.max(34.0)), Sense::hover());
    chip_icon(ui, icon, pos2(r.left() + 17.0, r.center().y), 34.0, p.primary, 0.13);
    let y = r.center().y - th / 2.0;
    let ty = t.size().y;
    ui.painter().galley(pos2(r.left() + 46.0, y), t, p.on_surface);
    if let Some(s) = s {
        ui.painter().galley(pos2(r.left() + 46.0, y + ty + 2.0), s, p.on_surface_variant);
    }
    ui.add_space(8.0);
}

/// Card heading with a switch for the whole card.
pub fn section_switch(ui: &mut Ui, icon: Icon, title: &str, sub: &str, value: Option<bool>) -> Option<bool> {
    let top = ui.cursor().min;
    let right = ui.max_rect().right();
    section_beside(ui, icon, title, sub, 62.0);
    let r = Rect::from_center_size(pos2(right - 26.0, top.y + 17.0), vec2(50.0, 28.0));
    let mut v = value.unwrap_or(false);
    let b = egui::UiBuilder::new().id_salt(("head", title)).max_rect(r).layout(Layout::left_to_right(Align::Center));
    m3_switch(&mut ui.new_child(b), &mut v).then_some(v)
}

/// Icon on a tinted rounded square. `t` is the strength of the tint.
pub fn chip_icon(ui: &Ui, icon: Icon, c: Pos2, size: f32, col: Color32, t: f32) {
    let p = palette();
    let fill = color_lerp(p.surface_container, col, t);
    let r = Rect::from_center_size(c, Vec2::splat(size));
    ui.painter().rect_filled(r, Rounding::same(size * 0.32), fill);
    paint(ui.painter(), icon, c, size * 0.55, col, fill);
}

/// A card that is one large switch. Returns the new value when clicked.
pub fn switch_tile(
    ui: &mut Ui,
    size: Vec2,
    icon: Icon,
    title: &str,
    sub: &str,
    value: Option<bool>,
) -> Option<bool> {
    let p = palette();
    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
    let resp = ui.interact(r, ui.id().with(("tile", title)), Sense::click());
    hand_on_hover(&resp);
    let on = value == Some(true);
    let t = ui.ctx().animate_bool_with_time(resp.id.with("on"), on, 0.16);
    let h = ui.ctx().animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.10);
    let line = color_lerp(p.outline_variant, p.primary, (t * 0.55).max(h * 0.4));
    let base = color_lerp(p.surface_container, p.primary, 0.07 * t);
    let b = m3_card_frame(0.0);
    ui.painter().add(b.shadow.as_shape(r, b.rounding));
    ui.painter().rect(r, b.rounding, base, Stroke::new(1.0_f32, line));
    chip_icon(
        ui,
        icon,
        pos2(r.left() + 34.0, r.center().y),
        38.0,
        color_lerp(p.on_surface_variant, p.primary, t),
        0.10 + 0.08 * t,
    );
    let (x0, x1) = (r.left() + 64.0, r.right() - 74.0);
    let g = ui.painter().layout(title.to_owned(), font_medium(13.0), p.on_surface, x1 - x0);
    let s = ui.painter().layout(sub.to_owned(), font_regular(11.4), p.on_surface_variant, x1 - x0);
    let y = r.center().y - (g.size().y + s.size().y + 2.0) / 2.0;
    let sy = y + g.size().y + 2.0;
    ui.painter().galley(pos2(x0, y), g, p.on_surface);
    ui.painter().galley(pos2(x0, sy), s, p.on_surface_variant);
    let sw = Rect::from_center_size(pos2(r.right() - 39.0, r.center().y), vec2(50.0, 28.0));
    let mut v = on;
    let mut child = ui.new_child(
        egui::UiBuilder::new().id_salt(("switch", title)).max_rect(sw).layout(Layout::left_to_right(Align::Center)),
    );
    let hit = m3_switch(&mut child, &mut v) || resp.clicked();
    hit.then_some(!on)
}

/// Rounded label for a short fact.
pub fn pill_label(ui: &mut Ui, text: &str) {
    let p = palette();
    let g = ui.painter().layout_no_wrap(text.to_owned(), font_medium(11.4), p.on_surface_variant);
    let (r, _) = ui.allocate_exact_size(vec2(g.size().x + 20.0, 24.0), Sense::hover());
    ui.painter().rect_filled(r, Rounding::same(12.0), p.surface_container_high);
    ui.painter().galley(r.center() - g.size() * 0.5, g, p.on_surface_variant);
}

/// Title and explanation on the left, a control of width `cw` on the right.
pub fn row<R>(ui: &mut Ui, title: &str, sub: &str, cw: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    row_sized(ui, title, sub, vec2(cw, 0.0), add)
}

/// A row for a control that is higher than usual: keeps its distance to the lines around it.
pub fn row_sized<R>(ui: &mut Ui, title: &str, sub: &str, control: egui::Vec2, add: impl FnOnce(&mut Ui) -> R) -> R {
    let cw = control.x;
    let p = palette();
    let w = ui.available_width();
    let tw = (w - cw - 12.0).max(60.0);
    let layout = |ui: &Ui, s: &str, f: FontId, c: Color32| {
        ui.painter().layout(s.to_owned(), f, c, tw)
    };
    let t = layout(ui, title, font_medium(13.0), p.on_surface);
    let s = (!sub.is_empty()).then(|| layout(ui, sub, font_regular(11.5), p.on_surface_variant));
    let th = t.size().y + s.as_ref().map_or(0.0, |s| s.size().y + 2.0);
    let (r, _) = ui.allocate_exact_size(vec2(w, (th + 12.0).max(44.0).max(control.y + 16.0)), Sense::hover());
    let y = r.center().y - th / 2.0;
    let ty = t.size().y;
    ui.painter().galley(pos2(r.left(), y), t, p.on_surface);
    if let Some(s) = s {
        ui.painter().galley(pos2(r.left(), y + ty + 2.0), s, p.on_surface_variant);
    }
    let area = Rect::from_min_max(pos2(r.right() - cw, r.top()), r.max);
    let mut child = ui.new_child(
        egui::UiBuilder::new().max_rect(area).layout(Layout::right_to_left(Align::Center)),
    );
    add(&mut child)
}

pub fn separator(ui: &mut Ui) {
    let p = palette();
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(
        r.x_range(),
        r.center().y,
        Stroke::new(1.0_f32, color_lerp(p.surface_container, p.outline_variant, 0.7)),
    );
}

/// A switch row. Shows the switch as unavailable until the device reported a value.
pub fn toggle(ui: &mut Ui, title: &str, sub: &str, value: Option<bool>) -> Option<bool> {
    row(ui, title, sub, 52.0, |ui| {
        let mut v = value.unwrap_or(false);
        ui.push_id(title, |ui| m3_switch(ui, &mut v)).inner.then_some(v)
    })
}

/// One row of joined segments with a sliding highlight.
fn segments<S: AsRef<str>>(ui: &mut Ui, id: egui::Id, labels: &[S], selected: Option<usize>) -> Option<usize> {
    let p = palette();
    let (track, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::hover());
    ui.painter().rect_filled(track, Rounding::same(19.0), p.surface_container_high);
    let inner = track.shrink(3.0);
    let w = inner.width() / labels.len().max(1) as f32;
    let seg = |i: f32| Rect::from_min_size(pos2(inner.left() + w * i, inner.top()), vec2(w, inner.height()));
    let show = ui.ctx().animate_bool_with_time(id.with("show"), selected.is_some(), 0.14);
    let spot = ui.data(|d| d.get_temp::<usize>(id.with("spot")));
    if let Some(i) = selected {
        ui.data_mut(|d| d.insert_temp(id.with("spot"), i));
    }
    if let Some(i) = selected.or(spot) {
        // Slides between segments, but appears in place.
        let time = if spot.is_none() { 0.0 } else { 0.16 };
        let x = ui.ctx().animate_value_with_time(id.with("x"), i as f32, time);
        if show > 0.01 {
            ui.painter().rect(
                seg(x),
                Rounding::same(16.0),
                color_lerp(p.surface_container_high, p.primary_container, show),
                Stroke::new(1.2_f32, color_lerp(p.surface_container_high, p.primary, show)),
            );
        }
    }
    let mut hit = None;
    for (i, label) in labels.iter().enumerate() {
        let r = seg(i as f32);
        let resp = ui.interact(r, id.with(i), Sense::click());
        hand_on_hover(&resp);
        let on = selected == Some(i);
        let t = ui.ctx().animate_bool_with_time(resp.id.with("on"), on, 0.14);
        let h = ui.ctx().animate_bool_with_time(resp.id.with("hov"), resp.hovered() && !on, 0.10);
        if h > 0.01 {
            let f = color_lerp(p.surface_container_high, p.surface_container_highest, h * 0.7);
            ui.painter().rect_filled(r, Rounding::same(16.0), f);
        }
        text_in(ui, r.shrink2(vec2(6.0, 0.0)), label.as_ref(), font_medium(12.3),
            color_lerp(p.on_surface_variant, p.on_primary_container, t.max(h * 0.4)));
        if resp.clicked() {
            hit = Some(i);
        }
    }
    hit
}

/// Equal-width choices: one joined row, or pills in rows of `cols`. Returns the clicked index.
pub fn choices<S: AsRef<str>>(
    ui: &mut Ui,
    key: impl Hash,
    labels: &[S],
    selected: Option<usize>,
    cols: usize,
) -> Option<usize> {
    let p = palette();
    let cols = cols.clamp(1, labels.len().max(1));
    if cols == labels.len() && cols > 1 {
        let id = ui.id().with(key);
        return segments(ui, id, labels, selected);
    }
    let gap = 8.0;
    let w = ((ui.available_width() - gap * (cols as f32 - 1.0)) / cols as f32).floor();
    let id = ui.id().with(key);
    let mut hit = None;
    let rows = labels.len().div_ceil(cols);
    let (area, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), rows as f32 * 34.0 + (rows.max(1) - 1) as f32 * gap),
        Sense::hover(),
    );
    for (i, label) in labels.iter().enumerate() {
        let r = Rect::from_min_size(
            area.min + vec2((i % cols) as f32 * (w + gap), (i / cols) as f32 * (34.0 + gap)),
            vec2(w, 34.0),
        );
        let resp = ui.interact(r, id.with(i), Sense::click());
        let on = selected == Some(i);
        pill(ui, &resp, r, on, p);
        let t = ui.ctx().animate_bool_with_time(resp.id.with("on"), on, 0.14);
        text_in(ui, r.shrink2(vec2(8.0, 0.0)), label.as_ref(), font_medium(12.3),
            color_lerp(p.on_surface, p.on_primary_container, t));
        if resp.clicked() && ui.is_enabled() {
            hit = Some(i);
        }
    }
    hit
}

fn pill(ui: &Ui, resp: &egui::Response, r: Rect, on: bool, p: Palette) {
    hand_on_hover(resp);
    let t = ui.ctx().animate_bool_with_time(resp.id.with("on"), on, 0.14);
    let h = ui.ctx().animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.10);
    let fill = color_lerp(
        color_lerp(p.surface_container_high, p.surface_container_highest, h * 0.6),
        p.primary_container,
        t,
    );
    ui.painter().rect(
        r,
        Rounding::same((r.height() * 0.5).min(17.0)),
        fill,
        Stroke::new(1.2_f32, color_lerp(Color32::TRANSPARENT, p.primary, t)),
    );
}

/// Centred single-line text, shortened with "…" when it does not fit.
pub fn text_in(ui: &Ui, r: Rect, text: &str, font: FontId, color: Color32) {
    let mut job = egui::text::LayoutJob::single_section(
        text.to_owned(),
        egui::TextFormat::simple(font, color),
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(r.width());
    let g = ui.painter().layout_job(job);
    ui.painter().galley(r.center() - g.size() * 0.5, g, color);
}

/// Large icon tiles, for the noise modes.
pub fn tiles(
    ui: &mut Ui,
    key: impl Hash,
    items: &[(Icon, &str)],
    selected: Option<usize>,
) -> Option<usize> {
    let p = palette();
    let gap = 10.0;
    let n = items.len().max(1) as f32;
    let w = ((ui.available_width() - gap * (n - 1.0)) / n).floor();
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 82.0), Sense::hover());
    let id = ui.id().with(key);
    let mut hit = None;
    for (i, (icon, label)) in items.iter().enumerate() {
        let r = Rect::from_min_size(area.min + vec2(i as f32 * (w + gap), 0.0), vec2(w, 82.0));
        let resp = ui.interact(r, id.with(i), Sense::click());
        hand_on_hover(&resp);
        let on = selected == Some(i);
        let t = ui.ctx().animate_bool_with_time(resp.id.with("on"), on, 0.16);
        let h = ui.ctx().animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.10);
        let fill = color_lerp(
            color_lerp(p.surface_container_high, p.surface_container_highest, h * 0.6),
            p.primary_container,
            t,
        );
        ui.painter().rect(
            r,
            Rounding::same(16.0 + 6.0 * t),
            fill,
            Stroke::new(1.4_f32, color_lerp(Color32::TRANSPARENT, p.primary, t)),
        );
        let fg = color_lerp(p.on_surface_variant, p.on_primary_container, t);
        paint(ui.painter(), *icon, pos2(r.center().x, r.top() + 31.0), 28.0, fg, fill);
        text_in(
            ui,
            Rect::from_center_size(pos2(r.center().x, r.bottom() - 17.0), vec2(w - 12.0, 16.0)),
            label,
            font_medium(12.3),
            color_lerp(p.on_surface, p.on_primary_container, t),
        );
        if resp.clicked() {
            hit = Some(i);
        }
    }
    hit
}

/// One battery of a device.
pub struct Battery {
    /// Short name shown inside the ring.
    pub mark: &'static str,
    pub label: &'static str,
    pub percent: Option<u8>,
    pub charging: bool,
    /// The level is from an earlier time.
    pub old: bool,
}

impl Battery {
    fn color(&self, p: Palette) -> Color32 {
        match self.percent {
            _ if self.old => p.outline,
            Some(x) if x <= 15 && !self.charging => p.danger,
            Some(x) if x <= 30 && !self.charging => p.warning,
            _ => p.success,
        }
    }

    fn text(&self) -> String {
        self.percent.map_or("–".to_owned(), |x| format!("{x}%"))
    }
}

/// Level ring, filled from the top. `v` is 0 to 1.
fn ring(painter: &egui::Painter, c: Pos2, radius: f32, width: f32, v: f32, col: Color32, track: Color32) {
    painter.circle_stroke(c, radius, Stroke::new(width, track));
    if v > 0.005 {
        let from = -PI / 2.0;
        let to = from + PI * 2.0 * v;
        arc(painter, c, radius, from, to, Stroke::new(width, col));
        for a in [from, to] {
            painter.circle_filled(pos2(c.x + a.cos() * radius, c.y + a.sin() * radius), width / 2.0, col);
        }
    }
}

/// Battery tile: ring, number and label side by side.
pub fn battery(ui: &mut Ui, size: Vec2, b: &Battery) -> egui::Response {
    let p = palette();
    let (r, resp) = ui.allocate_exact_size(size, Sense::hover());
    let bg = color_lerp(p.surface_container, p.surface_container_high, 0.6);
    ui.painter().rect_filled(r, Rounding::same(16.0), bg);
    let painter = ui.painter();
    let radius = 19.0;
    let c = pos2(r.left() + 14.0 + radius, r.center().y);
    let target = b.percent.unwrap_or(0) as f32 / 100.0;
    let v = ui.ctx().animate_value_with_time(resp.id.with("level"), target, 0.4);
    let col = b.color(p);
    ring(painter, c, radius, 4.5, v, col, p.surface_container_highest);
    if b.charging {
        paint(painter, Icon::Bolt, c, 19.0, col, bg);
    } else {
        painter.text(c, Align2::CENTER_CENTER, b.mark, font_bold(12.0), p.on_surface_variant);
    }
    let x = c.x + radius + 12.0;
    let fg = if b.percent.is_some() && !b.old { p.on_surface } else { p.on_surface_variant };
    painter.text(pos2(x, r.center().y - 8.0), Align2::LEFT_CENTER, b.text(), font_bold(17.0), fg);
    let label = match (b.charging, b.old && b.percent.is_some()) {
        (true, _) => format!("{} · charging", b.label),
        (_, true) => format!("{} · last known", b.label),
        _ => b.label.to_owned(),
    };
    let mut job = egui::text::LayoutJob::single_section(
        label,
        egui::TextFormat::simple(font_regular(11.4), p.on_surface_variant),
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width((r.right() - 8.0 - x).max(10.0));
    let g = painter.layout_job(job);
    painter.galley(pos2(x, r.center().y + 4.0), g, p.on_surface_variant);
    resp
}

/// Battery with the number inside the ring and the label below, for the popup.
/// `part` is how much of the level is shown, 0 to 1.
pub fn battery_ring(ui: &Ui, r: Rect, b: &Battery, part: f32) {
    let p = palette();
    let bg = color_lerp(p.surface_container, p.surface_container_high, 0.6);
    let c = pos2(r.center().x, r.top() + 38.0);
    let col = b.color(p);
    let ease = 1.0 - (1.0 - part).powi(3);
    let v = b.percent.unwrap_or(0) as f32 / 100.0 * ease;
    ring(ui.painter(), c, 25.0, 5.0, v, col, p.surface_container_highest);
    let fg = if b.percent.is_some() && !b.old { p.on_surface } else { p.on_surface_variant };
    let up = if b.charging { 4.0 } else { 0.0 };
    ui.painter().text(c - vec2(0.0, up), Align2::CENTER_CENTER, b.text(), font_bold(13.0), fg);
    if b.charging {
        paint(ui.painter(), Icon::Bolt, c + vec2(0.0, 11.0), 11.0, col, bg);
    }
    let line = Rect::from_center_size(pos2(r.center().x, r.bottom() - 17.0), vec2(r.width() - 8.0, 16.0));
    text_in(ui, line, b.label, font_medium(12.0), p.on_surface_variant);
}

/// Round button with a cross.
pub fn close_button(ui: &Ui, r: Rect, key: &str) -> bool {
    let p = palette();
    let resp = ui.interact(r, ui.id().with(key), Sense::click());
    hand_on_hover(&resp);
    let hot = resp.hovered();
    if hot {
        ui.painter().circle_filled(r.center(), r.width() / 2.0, p.surface_container_highest);
    }
    let col = if hot { p.on_surface } else { p.on_surface_variant };
    for m in [vec2(4.5, 4.5), vec2(4.5, -4.5)] {
        ui.painter().line_segment([r.center() - m, r.center() + m], Stroke::new(1.7_f32, col));
    }
    resp.clicked()
}

/// Drop-down button. Returns the index picked.
pub fn dropdown<S: AsRef<str>>(
    ui: &mut Ui,
    key: impl Hash,
    items: &[S],
    selected: Option<usize>,
    empty: &str,
    width: f32,
) -> Option<usize> {
    let p = palette();
    let id = ui.id().with(key);
    let (r, resp) = ui.allocate_exact_size(vec2(width, 32.0), Sense::click());
    let popup = id.with("popup");
    let open = ui.memory(|m| m.is_popup_open(popup));
    pill(ui, &resp, r, false, p);
    if open {
        ui.painter().rect_stroke(r, Rounding::same(16.0), Stroke::new(1.4_f32, p.primary));
    }
    let label = selected.and_then(|i| items.get(i)).map_or(empty, |s| s.as_ref());
    let fg = if selected.is_some() { p.on_surface } else { p.on_surface_variant };
    let mut job = egui::text::LayoutJob::single_section(
        label.to_owned(),
        egui::TextFormat::simple(font_medium(12.2), fg),
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(r.width() - 40.0);
    let g = ui.painter().layout_job(job);
    ui.painter().galley(pos2(r.left() + 14.0, r.center().y - g.size().y / 2.0), g, fg);
    let c = pos2(r.right() - 16.0, r.center().y);
    let d = if open { -1.0 } else { 1.0 };
    ui.painter().add(Shape::line(
        vec![c + vec2(-4.0, -2.0 * d), c + vec2(0.0, 2.0 * d), c + vec2(4.0, -2.0 * d)],
        Stroke::new(1.6_f32, p.on_surface_variant),
    ));
    if resp.clicked() {
        ui.memory_mut(|m| m.toggle_popup(popup));
    }
    let mut hit = None;
    let below = ui.ctx().screen_rect().bottom() - r.bottom();
    let side = if below < 250.0 && r.top() > below {
        egui::AboveOrBelow::Above
    } else {
        egui::AboveOrBelow::Below
    };
    egui::popup_above_or_below_widget(
        ui,
        popup,
        &resp,
        side,
        egui::PopupCloseBehavior::CloseOnClick,
        |ui| {
            egui::ScrollArea::vertical().max_height(250.0).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.set_width(width - 14.0);
                for (i, item) in items.iter().enumerate() {
                    let w = ui.available_width();
                    let (ir, iresp) = ui.allocate_exact_size(vec2(w, 30.0), Sense::click());
                    hand_on_hover(&iresp);
                    let on = selected == Some(i);
                    if on || iresp.hovered() {
                        let f = if on { p.primary_container } else { p.surface_container_high };
                        ui.painter().rect_filled(ir, Rounding::same(10.0), f);
                    }
                    let fg = if on { p.on_primary_container } else { p.on_surface };
                    ui.painter().text(
                        pos2(ir.left() + 10.0, ir.center().y),
                        Align2::LEFT_CENTER,
                        item.as_ref(),
                        font_medium(12.2),
                        fg,
                    );
                    if on && open && ui.data(|d| d.get_temp::<bool>(popup)).is_none() {
                        iresp.scroll_to_me(Some(Align::Center));
                    }
                    if iresp.clicked() {
                        hit = Some(i);
                    }
                }
                ui.data_mut(|d| d.insert_temp(popup, true));
            });
        },
    );
    if !open {
        ui.data_mut(|d| d.remove::<bool>(popup));
    }
    hit
}

/// Text box in the app's style.
pub fn text_field<'a>(text: &'a mut String, hint: &str, width: f32) -> egui::TextEdit<'a> {
    egui::TextEdit::singleline(text)
        .hint_text(body_text(hint, 12.6, palette().outline))
        .char_limit(24)
        .font(font_regular(12.6))
        .margin(egui::Margin::symmetric(12.0, 8.0))
        .desired_width(width)
}

/// Slider with evenly spaced stops. Returns the new stop when it changes.
pub fn steps(ui: &mut Ui, key: impl Hash, value: Option<u8>, max: u8) -> Option<u8> {
    let p = palette();
    let mut v = value.unwrap_or(0) as f32;
    let w = ui.available_width();
    ui.push_id(key, |ui| {
        m3_chunky_slider(ui, &mut v, 0.0, max as f32, 1.0, w, p.primary).then_some(v as u8)
    })
    .inner
}

/// Status pill of fixed height.
pub fn badge(ui: &mut Ui, text: &str, col: Color32) {
    let p = palette();
    let g = ui.painter().layout_no_wrap(text.to_owned(), font_bold(10.5), col);
    let (r, _) = ui.allocate_exact_size(vec2(g.size().x + 24.0, 24.0), Sense::hover());
    ui.painter().rect(
        r,
        Rounding::same(12.0),
        color_lerp(p.surface, col, 0.13),
        Stroke::new(1.0_f32, color_lerp(p.surface, col, 0.5)),
    );
    ui.painter().galley(r.center() - g.size() * 0.5, g, col);
}

/// Small label and value, one under the other.
pub fn fact(ui: &mut Ui, label: &str, value: &str) {
    let p = palette();
    row(ui, label, "", 170.0, |ui| {
        let r = ui.max_rect();
        ui.painter().text(r.right_center(), egui::Align2::RIGHT_CENTER, value, FontId::monospace(12.0), p.on_surface);
    });
}

/// The ten-band equalizer. Returns the bands while they are being dragged.
pub fn equalizer(
    ui: &mut Ui,
    bands: &[i8; 10],
    names: &[&str; 10],
    limit: i8,
) -> Option<[i8; 10]> {
    let p = palette();
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 196.0), Sense::hover());
    let painter = ui.painter().clone();
    let plot = Rect::from_min_max(r.min + vec2(34.0, 12.0), r.max - vec2(8.0, 28.0));
    let y = |v: f32| plot.center().y - v / limit as f32 * plot.height() / 2.0;
    for db in [-limit, -limit / 2, 0, limit / 2, limit] {
        let c = color_lerp(p.surface_container, p.outline_variant, if db == 0 { 1.0 } else { 0.55 });
        painter.hline(plot.x_range(), y(db as f32), Stroke::new(1.0_f32, c));
        painter.text(
            pos2(plot.left() - 8.0, y(db as f32)),
            Align2::RIGHT_CENTER,
            if db > 0 { format!("+{db}") } else { db.to_string() },
            font_mono(10.0),
            p.on_surface_variant,
        );
    }
    let step = plot.width() / 10.0;
    let x = |i: usize| plot.left() + step * (i as f32 + 0.5);
    let accent = p.primary;
    // Smooth curve through the bands, filled down to 0 dB.
    let shown: Vec<f32> = (0..10)
        .map(|i| ui.ctx().animate_value_with_time(ui.id().with(("eq", i)), bands[i] as f32, 0.08))
        .collect();
    let at = |i: isize| shown[i.clamp(0, 9) as usize];
    let mut line: Vec<Pos2> = Vec::new();
    for i in 0..9isize {
        for k in 0..14 {
            let t = k as f32 / 14.0;
            let (a, b, c, d) = (at(i - 1), at(i), at(i + 1), at(i + 2));
            let v = 0.5
                * (2.0 * b
                    + (c - a) * t
                    + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t
                    + (3.0 * b - a - 3.0 * c + d) * t * t * t);
            line.push(pos2(
                x(i as usize) + step * t,
                y(v.clamp(-(limit as f32), limit as f32)),
            ));
        }
    }
    line.push(pos2(x(9), y(shown[9])));
    let fill = color_lerp(p.surface_container, accent, 0.16);
    // One mesh, so there are no seams between the slices.
    let mut mesh = egui::Mesh::default();
    for q in &line {
        mesh.colored_vertex(*q, fill);
        mesh.colored_vertex(pos2(q.x, y(0.0)), fill);
    }
    for i in 0..line.len() as u32 - 1 {
        mesh.add_triangle(i * 2, i * 2 + 1, i * 2 + 2);
        mesh.add_triangle(i * 2 + 1, i * 2 + 2, i * 2 + 3);
    }
    painter.add(Shape::mesh(mesh));
    painter.hline(plot.x_range(), y(0.0), Stroke::new(1.0_f32, p.outline_variant));
    painter.add(Shape::line(line, Stroke::new(2.2_f32, accent)));

    let mut out = None;
    for i in 0..10 {
        let col = Rect::from_min_max(
            pos2(x(i) - step / 2.0, r.top()),
            pos2(x(i) + step / 2.0, plot.bottom() + 10.0),
        );
        let resp = ui.interact(col, ui.id().with(("band", i)), Sense::click_and_drag());
        let hot = resp.hovered() || resp.dragged();
        if hot {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
            painter.vline(x(i), plot.y_range(), Stroke::new(1.0_f32, p.outline_variant));
        }
        let c = pos2(x(i), y(shown[i]));
        painter.circle(
            c,
            if hot { 8.0 } else { 6.5 },
            accent,
            Stroke::new(2.5_f32, p.surface_container),
        );
        painter.text(
            pos2(x(i), r.bottom() - 8.0),
            Align2::CENTER_CENTER,
            names[i],
            font_mono(10.5),
            if hot { p.on_surface } else { p.on_surface_variant },
        );
        if hot {
            let v = bands[i];
            let label = if v > 0 { format!("+{v} dB") } else { format!("{v} dB") };
            let above = c.y - plot.top() > 26.0;
            painter.text(
                pos2(c.x, if above { c.y - 18.0 } else { c.y + 18.0 }),
                Align2::CENTER_CENTER,
                label,
                font_bold(10.5),
                p.on_surface,
            );
        }
        if resp.dragged() || resp.clicked() {
            if let Some(m) = resp.interact_pointer_pos() {
                let v = ((plot.center().y - m.y) / (plot.height() / 2.0) * limit as f32)
                    .round()
                    .clamp(-(limit as f32), limit as f32) as i8;
                if v != bands[i] {
                    let mut b = *bands;
                    b[i] = v;
                    out = Some(b);
                }
            }
        }
    }
    out
}

/// Lowest and highest frequency of a measured curve.
const CURVE_HZ: (f32, f32) = (20.3, 17000.0);

/// A measured frequency response, with another one dashed for comparison.
pub fn response(ui: &mut Ui, name: &str, curve: &[f32], other: Option<(&str, &[f32])>) {
    const RANGE: f32 = 15.0;
    /// Measuring rigs disagree above this.
    const SURE_HZ: f32 = 7000.0;
    let p = palette();
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 220.0), Sense::hover());
    let painter = ui.painter();
    let plot = Rect::from_min_max(r.min + vec2(34.0, 26.0), r.max - vec2(8.0, 24.0));
    let (lo, hi) = (20f32.ln(), 20000f32.ln());
    let x = |hz: f32| plot.left() + (hz.ln() - lo) / (hi - lo) * plot.width();
    let y = |db: f32| plot.center().y - db / RANGE * plot.height() / 2.0;
    let grid = |t: f32| Stroke::new(1.0_f32, color_lerp(p.surface_container, p.outline_variant, t));
    for db in [-15i32, -10, -5, 0, 5, 10, 15] {
        painter.hline(plot.x_range(), y(db as f32), grid(if db == 0 { 1.0 } else { 0.5 }));
        painter.text(
            pos2(plot.left() - 8.0, y(db as f32)),
            Align2::RIGHT_CENTER,
            if db > 0 { format!("+{db}") } else { db.to_string() },
            font_mono(10.0),
            p.on_surface_variant,
        );
    }
    for (hz, text) in [
        (20.0, "20"),
        (50.0, "50"),
        (100.0, "100"),
        (200.0, "200"),
        (500.0, "500"),
        (1000.0, "1k"),
        (2000.0, "2k"),
        (5000.0, "5k"),
        (10000.0, "10k"),
        (20000.0, "20k"),
    ] {
        painter.vline(x(hz), plot.y_range(), grid(0.4));
        let at = pos2(x(hz).clamp(plot.left() + 6.0, plot.right() - 8.0), r.bottom() - 8.0);
        painter.text(at, Align2::CENTER_CENTER, text, font_mono(10.5), p.on_surface_variant);
    }
    let hz = |i: usize, n: usize| {
        CURVE_HZ.0 * (CURVE_HZ.1 / CURVE_HZ.0).powf(i as f32 / (n - 1).max(1) as f32)
    };
    let points = |c: &[f32]| -> Vec<(f32, Pos2)> {
        c.iter()
            .enumerate()
            .map(|(i, v)| (hz(i, c.len()), pos2(x(hz(i, c.len())), y(v.clamp(-RANGE, RANGE)))))
            .collect()
    };
    let part = |all: &[(f32, Pos2)], sure: bool| -> Vec<Pos2> {
        let cut = all.partition_point(|q| q.0 <= SURE_HZ);
        let range = if sure { &all[..cut] } else { &all[cut.saturating_sub(1)..] };
        range.iter().map(|q| q.1).collect()
    };
    if let Some((_, c)) = other {
        let all = points(c);
        for (sure, t) in [(true, 0.75), (false, 0.4)] {
            let st = Stroke::new(1.4_f32, color_lerp(p.surface_container, p.on_surface_variant, t));
            painter.extend(Shape::dashed_line(&part(&all, sure), st, 5.0, 4.0));
        }
    }
    let all = points(curve);
    for (sure, t) in [(false, 0.45), (true, 1.0)] {
        let st = Stroke::new(2.4_f32, color_lerp(p.surface_container, p.primary, t));
        painter.add(Shape::line(part(&all, sure), st));
    }
    // Names of the lines.
    let mut right = plot.right();
    let mut key = |text: &str, col: Color32, dashed: bool| {
        let g = painter.layout_no_wrap(text.to_owned(), font_medium(11.4), p.on_surface_variant);
        let at = pos2(right - g.size().x, r.top() + 10.0);
        let w = 20.0;
        let l = [pos2(at.x - w - 6.0, at.y), pos2(at.x - 6.0, at.y)];
        if dashed {
            painter.extend(Shape::dashed_line(&l, Stroke::new(1.6_f32, col), 5.0, 3.0));
        } else {
            painter.line_segment(l, Stroke::new(2.4_f32, col));
        }
        right = at.x - w - 22.0;
        painter.galley(at - vec2(0.0, g.size().y / 2.0), g, p.on_surface_variant);
    };
    if let Some((n, _)) = other {
        key(&format!("{n} for comparison"), p.on_surface_variant, true);
    }
    key(name, p.primary, false);
    painter.text(
        pos2(plot.left(), r.top() + 10.0),
        Align2::LEFT_CENTER,
        "Fainter above 7 kHz: less certain",
        font_regular(11.0),
        p.on_surface_variant,
    );
    // Reading under the pointer.
    if let Some(m) = resp.hover_pos().filter(|m| plot.x_range().contains(m.x)) {
        let near = all.iter().zip(curve).min_by(|a, b| {
            (a.0 .1.x - m.x).abs().total_cmp(&(b.0 .1.x - m.x).abs())
        });
        if let Some(((f, at), v)) = near {
            painter.vline(at.x, plot.y_range(), Stroke::new(1.0_f32, p.outline));
            painter.circle(*at, 4.5, p.primary, Stroke::new(2.0_f32, p.surface_container));
            let f = if *f >= 1000.0 { format!("{:.1} kHz", f / 1000.0) } else { format!("{f:.0} Hz") };
            let g = painter.layout_no_wrap(format!("{f}   {v:+.1} dB"), font_medium(11.6), p.on_surface);
            let size = g.size() + vec2(18.0, 10.0);
            let left = (at.x - size.x / 2.0).clamp(plot.left(), plot.right() - size.x);
            let top = if at.y - plot.top() > size.y + 12.0 { at.y - size.y - 10.0 } else { at.y + 12.0 };
            let b = Rect::from_min_size(pos2(left, top), size);
            painter.rect_filled(b, Rounding::same(9.0), p.surface_container_highest);
            painter.galley(b.center() - g.size() / 2.0, g, p.on_surface);
        }
    }
}
