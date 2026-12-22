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

/// Card heading with an optional explanation.
pub fn heading(ui: &mut Ui, title: &str, sub: &str) {
    let p = palette();
    ui.spacing_mut().item_spacing.y = 2.0;
    ui.label(display_text(title, 14.5, p.on_surface));
    if !sub.is_empty() {
        ui.label(body_text(sub, 11.8, p.on_surface_variant));
    }
    ui.add_space(8.0);
}

/// Title and explanation on the left, a control of width `cw` on the right.
pub fn row<R>(ui: &mut Ui, title: &str, sub: &str, cw: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let p = palette();
    let w = ui.available_width();
    let tw = (w - cw - 12.0).max(60.0);
    let layout = |ui: &Ui, s: &str, f: FontId, c: Color32| {
        ui.painter().layout(s.to_owned(), f, c, tw)
    };
    let t = layout(ui, title, font_medium(13.0), p.on_surface);
    let s = (!sub.is_empty()).then(|| layout(ui, sub, font_regular(11.5), p.on_surface_variant));
    let th = t.size().y + s.as_ref().map_or(0.0, |s| s.size().y + 2.0);
    let (r, _) = ui.allocate_exact_size(vec2(w, (th + 12.0).max(44.0)), Sense::hover());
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

/// Equal-width pills in rows of `cols`. Returns the clicked index.
pub fn choices<S: AsRef<str>>(
    ui: &mut Ui,
    key: impl Hash,
    labels: &[S],
    selected: Option<usize>,
    cols: usize,
) -> Option<usize> {
    let p = palette();
    let cols = cols.clamp(1, labels.len().max(1));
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

/// Ring gauge with a label under it.
pub fn gauge(ui: &mut Ui, size: Vec2, label: &str, percent: Option<u8>, charging: bool) {
    let p = palette();
    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
    let radius = ((size.y - 22.0).min(size.x) / 2.0 - 5.0).min(36.0);
    let c = pos2(r.center().x, r.top() + radius + 5.0);
    let painter = ui.painter();
    let (from, sweep) = (PI * 0.75, PI * 1.5);
    let cap = |a: f32, col: Color32| {
        painter.circle_filled(pos2(c.x + a.cos() * radius, c.y + a.sin() * radius), 3.5, col);
    };
    arc(painter, c, radius, from, from + sweep, Stroke::new(7.0_f32, p.surface_container_highest));
    cap(from, p.surface_container_highest);
    cap(from + sweep, p.surface_container_highest);
    let target = percent.unwrap_or(0) as f32 / 100.0;
    let v = ui.ctx().animate_value_with_time(ui.id().with(("gauge", label)), target, 0.4);
    let col = match percent {
        Some(x) if x <= 15 && !charging => p.danger,
        Some(x) if x <= 30 && !charging => p.warning,
        _ => p.success,
    };
    if percent.is_some() && v > 0.005 {
        arc(painter, c, radius, from, from + sweep * v, Stroke::new(7.0_f32, col));
        cap(from, col);
        cap(from + sweep * v, col);
    }
    let text = percent.map_or("–".to_owned(), |x| format!("{x}%"));
    let fg = if percent.is_some() { p.on_surface } else { p.on_surface_variant };
    painter.text(c, Align2::CENTER_CENTER, text, font_bold(15.0), fg);
    if charging {
        paint(painter, Icon::Bolt, pos2(c.x, c.y + radius * 0.72), 13.0, col, p.surface_container);
    }
    painter.text(
        pos2(c.x, c.y + radius + 12.0),
        Align2::CENTER_CENTER,
        label,
        font_medium(11.8),
        p.on_surface_variant,
    );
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
        ui.label(mono_text(value, 12.0, p.on_surface));
    });
}

pub fn centered(ui: &mut Ui, w: f32, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.add_space(((ui.available_width() - w) / 2.0).max(0.0));
        add(ui);
    });
}

/// The ten-band equalizer. Returns the bands while they are being dragged.
pub fn equalizer(
    ui: &mut Ui,
    bands: &[i8; 10],
    names: &[&str; 10],
    limit: i8,
    active: bool,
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
    let accent = if active { p.primary } else { p.outline };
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
