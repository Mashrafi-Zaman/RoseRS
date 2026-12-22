//! Vector icons, drawn so they stay crisp at any scale.

use std::f32::consts::{FRAC_PI_4, PI, TAU};

use eframe::egui::{self, pos2, vec2, Color32, Painter, Pos2, Rect, Rounding, Shape, Stroke, Ui};

use crate::model::Kind;

pub fn draw_sun_icon(ui: &mut Ui, size: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), egui::Sense::hover());
    let p = ui.painter();
    let c = rect.center();
    p.circle_filled(c, size * 0.22, color);
    for i in 0..8 {
        let a = i as f32 * FRAC_PI_4;
        let at = |r: f32| pos2(c.x + a.cos() * size * r, c.y + a.sin() * size * r);
        p.line_segment([at(0.31), at(0.44)], Stroke::new(1.3_f32, color));
    }
}

pub fn draw_moon_icon(ui: &mut Ui, size: f32, color: Color32, cutout_bg: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), egui::Sense::hover());
    let p = ui.painter();
    let c = rect.center();
    p.circle_filled(c, size * 0.36, color);
    p.circle_filled(pos2(c.x + size * 0.16, c.y - size * 0.12), size * 0.29, cutout_bg);
}

pub fn draw_monitor_icon(ui: &mut Ui, size: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), egui::Sense::hover());
    let p = ui.painter();
    let c = rect.center();
    let scr = Rect::from_center_size(pos2(c.x, c.y - size * 0.08), vec2(size * 0.78, size * 0.56));
    let st = Stroke::new(1.3_f32, color);
    p.rect_stroke(scr, Rounding::same(1.8), st);
    let foot = scr.bottom() + size * 0.16;
    p.line_segment([pos2(c.x, scr.bottom()), pos2(c.x, foot)], st);
    p.line_segment([pos2(c.x - size * 0.22, foot), pos2(c.x + size * 0.22, foot)], st);
}

pub fn arc(p: &Painter, c: Pos2, r: f32, from: f32, to: f32, st: Stroke) {
    let n = ((r * (to - from).abs() / 2.0) as usize).clamp(8, 96);
    let pts: Vec<Pos2> = (0..=n)
        .map(|i| {
            let a = from + (to - from) * i as f32 / n as f32;
            pos2(c.x + a.cos() * r, c.y + a.sin() * r)
        })
        .collect();
    p.add(Shape::line(pts, st));
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Device(Kind),
    Sound,
    Controls,
    Settings,
    Anc,
    Wind,
    Normal,
    Trans,
    Bolt,
    Search,
}

/// Paints an icon centred on `c` in a box of `s` points. `bg` fills cut-outs.
pub fn paint(p: &Painter, icon: Icon, c: Pos2, s: f32, col: Color32, bg: Color32) {
    let st = Stroke::new((s * 0.085).max(1.3), col);
    let at = |x: f32, y: f32| pos2(c.x + x * s, c.y + y * s);
    let rect = |x0, y0, x1, y1| Rect::from_min_max(at(x0, y0), at(x1, y1));
    match icon {
        Icon::Device(Kind::Tws) => {
            for m in [-1.0f32, 1.0] {
                p.circle_filled(at(0.24 * m, -0.17), s * 0.2, col);
                let x = 0.16 * m;
                p.rect_filled(rect(x - 0.065, -0.17, x + 0.065, 0.42), Rounding::same(s * 0.065), col);
                p.circle_filled(at(0.26 * m, -0.19), s * 0.075, bg);
            }
        }
        Icon::Device(Kind::Head) => {
            arc(p, at(0.0, 0.05), s * 0.36, PI, TAU, st);
            for m in [-1.0f32, 1.0] {
                p.rect_filled(
                    Rect::from_center_size(at(0.34 * m, 0.19), vec2(s * 0.2, s * 0.38)),
                    Rounding::same(s * 0.09),
                    col,
                );
            }
        }
        Icon::Device(Kind::Speaker) => {
            p.rect_stroke(rect(-0.28, -0.43, 0.28, 0.43), Rounding::same(s * 0.12), st);
            p.circle_stroke(at(0.0, 0.13), s * 0.15, st);
            p.circle_filled(at(0.0, -0.22), s * 0.07, col);
        }
        Icon::Device(Kind::Mic) => {
            p.rect_filled(rect(-0.14, -0.44, 0.14, 0.1), Rounding::same(s * 0.14), col);
            arc(p, at(0.0, -0.04), s * 0.27, 0.0, PI, st);
            p.line_segment([at(0.0, 0.23), at(0.0, 0.42)], st);
            p.line_segment([at(-0.17, 0.42), at(0.17, 0.42)], st);
        }
        Icon::Sound => {
            for (i, h) in [0.18, 0.36, 0.24, 0.42, 0.14].into_iter().enumerate() {
                let x = (i as f32 - 2.0) * 0.19;
                p.line_segment([at(x, -h), at(x, h)], Stroke::new(s * 0.1, col));
                p.circle_filled(at(x, -h), s * 0.05, col);
                p.circle_filled(at(x, h), s * 0.05, col);
            }
        }
        Icon::Controls => {
            // A finger tap: ripple above a rounded finger.
            arc(p, at(0.0, -0.1), s * 0.31, PI * 0.95, PI * 2.05, st);
            p.rect_filled(rect(-0.1, -0.2, 0.1, 0.3), Rounding::same(s * 0.1), col);
            p.rect_filled(rect(-0.26, 0.12, 0.26, 0.44), Rounding::same(s * 0.13), col);
        }
        Icon::Settings => {
            let r = s * 0.27;
            p.circle_stroke(c, r, Stroke::new(s * 0.12, col));
            for i in 0..8 {
                let a = i as f32 * FRAC_PI_4;
                let q = |k: f32| pos2(c.x + a.cos() * s * k, c.y + a.sin() * s * k);
                p.line_segment([q(0.31), q(0.44)], Stroke::new(s * 0.12, col));
            }
        }
        Icon::Anc | Icon::Normal | Icon::Trans => {
            p.circle_filled(at(0.0, -0.13), s * 0.13, col);
            let mut body: Vec<Pos2> = (0..=16)
                .map(|i| {
                    let a = PI + PI * i as f32 / 16.0;
                    pos2(c.x + a.cos() * s * 0.22, c.y + s * 0.27 + a.sin() * s * 0.2)
                })
                .collect();
            body.push(body[0]);
            p.add(Shape::convex_polygon(body, col, Stroke::NONE));
            if icon == Icon::Anc {
                // A closed shell keeps the noise out.
                arc(p, c, s * 0.45, PI * 0.72, PI * 2.28, st);
            } else if icon == Icon::Trans {
                // Waves that reach the listener.
                for m in [0.0f32, PI] {
                    for r in [0.35, 0.48] {
                        arc(p, at(0.0, -0.02), s * r, m - 0.5, m + 0.5, st);
                    }
                }
            }
        }
        Icon::Wind => {
            let line = |y: f32, len: f32, up: f32| {
                let x1 = -0.42 + len;
                let r = 0.12 * s;
                p.line_segment([at(-0.42, y), at(x1, y)], st);
                let cc = pos2(at(x1, y).x, at(x1, y).y - up * r);
                let (a, b) = if up > 0.0 { (PI / 2.0, -PI * 0.75) } else { (-PI / 2.0, PI * 0.75) };
                arc(p, cc, r, a, b, st);
            };
            line(-0.08, 0.66, 1.0);
            line(0.1, 0.5, -1.0);
            p.line_segment([at(-0.3, -0.27), at(-0.06, -0.27)], st);
        }
        Icon::Bolt => {
            let pts = vec![at(0.1, -0.48), at(-0.26, 0.08), at(-0.02, 0.08)];
            p.add(Shape::convex_polygon(pts, col, Stroke::NONE));
            let pts = vec![at(-0.1, 0.48), at(0.26, -0.08), at(0.02, -0.08)];
            p.add(Shape::convex_polygon(pts, col, Stroke::NONE));
        }
        Icon::Search => {
            p.circle_stroke(at(-0.07, -0.07), s * 0.26, st);
            p.line_segment([at(0.13, 0.13), at(0.36, 0.36)], st);
        }
    }
}
