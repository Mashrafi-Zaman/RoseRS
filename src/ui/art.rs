//! Device illustrations in the app's own colours.

use std::f32::consts::{PI, TAU};

use eframe::egui::{pos2, vec2, Color32, Mesh, Painter, Pos2, Rect, Rounding, Shape, Stroke};

use eframe::egui::epaint::EllipseShape;

use super::icons::arc;
use super::{color_lerp, Palette};
use crate::model::{Kind, Model};
use crate::pictures::{self, View};

/// What to show: a kind of device, or a certain one with its real picture if there is one.
#[derive(Clone, Copy)]
pub enum Art<'a> {
    Kind(Kind),
    Device(&'a Model, &'a str, View),
}

/// Draws a device in `r` with a soft glow behind it.
pub fn device(p: &Painter, art: Art, r: Rect, pal: Palette) {
    let c = r.center();
    // See-through, so that its oval does not show while a popup fades.
    let light = |t: f32| pal.primary.gamma_multiply(t);
    let mut glow = Mesh::default();
    let (rx, ry) = (r.width() * 0.5, r.height() * 0.5);
    glow.colored_vertex(c, light(0.26));
    for i in 0..48u32 {
        let a = TAU * i as f32 / 48.0;
        // Two rings, so the light falls off softly.
        for (k, t) in [(0.55, 0.11), (1.0, 0.0)] {
            glow.colored_vertex(
                pos2(c.x + a.cos() * rx * k, c.y + a.sin() * ry * k),
                light(t),
            );
        }
        let (n, m) = (1 + i * 2, 1 + (i + 1) % 48 * 2);
        glow.add_triangle(0, n, m);
        glow.add_triangle(n, n + 1, m);
        glow.add_triangle(m, n + 1, m + 1);
    }
    p.add(Shape::mesh(glow));
    figure(p, art, r, pal);
}

/// Draws a device centred in `r`, the drawings about 210 × 130 points.
pub fn figure(p: &Painter, art: Art, r: Rect, pal: Palette) {
    let kind = match art {
        Art::Kind(k) => k,
        Art::Device(m, key, view) => {
            let h = (r.height() - 8.0).min(132.0);
            let room = Rect::from_center_size(r.center(), vec2(r.width().min(if view == View::Pair { 270.0 } else { 230.0 }) - 16.0, h));
            if pictures::draw(p, m, key, view, room) {
                return;
            }
            m.kind
        }
    };
    let c = r.center();
    let base = if pal.is_dark { Color32::from_rgb(66, 76, 104) } else { Color32::from_rgb(214, 222, 238) };
    let tone = |t: f32| color_lerp(base, Color32::WHITE, t);
    let shade = |t: f32| color_lerp(base, Color32::from_rgb(12, 16, 28), t);
    let edge = Stroke::new(1.0_f32, if pal.is_dark { tone(0.18) } else { shade(0.22) });
    let at = |x: f32, y: f32| pos2(c.x + x, c.y + y);
    let dark_part = shade(if pal.is_dark { 0.62 } else { 0.5 });
    match kind {
        Kind::Tws => {
            for m in [-1.0f32, 1.0] {
                let x = |v: f32| v * m;
                // Stem, head, ear tip and speaker mesh.
                let stem = Rect::from_center_size(at(x(33.0), 24.0), vec2(17.0, 68.0));
                p.rect(stem, Rounding::same(8.5), tone(0.06), edge);
                p.rect_filled(
                    Rect::from_center_size(at(x(33.0), 48.0), vec2(5.0, 9.0)),
                    Rounding::same(2.5),
                    dark_part,
                );
                p.add(Shape::Ellipse(EllipseShape {
                    center: at(x(17.0), -25.0),
                    radius: vec2(13.0, 16.0),
                    fill: shade(0.18),
                    stroke: edge,
                }));
                p.circle(at(x(38.0), -23.0), 25.0, tone(0.1), edge);
                p.circle(at(x(38.0), -23.0), 17.0, tone(0.04), Stroke::new(1.0_f32, tone(0.2)));
                arc(
                    p,
                    at(x(38.0), -23.0),
                    21.0,
                    if m > 0.0 { -1.3 } else { PI + 0.2 },
                    if m > 0.0 { -0.2 } else { PI + 1.3 },
                    Stroke::new(2.5_f32, tone(0.42)),
                );
                p.rect_filled(
                    Rect::from_center_size(at(x(33.0), 16.0), vec2(4.0, 13.0)),
                    Rounding::same(2.0),
                    pal.primary,
                );
            }
        }
        Kind::Head => {
            let cc = at(0.0, 2.0);
            arc(p, cc, 54.0, PI * 1.03, TAU - PI * 0.03, Stroke::new(12.0_f32, shade(0.12)));
            arc(p, cc, 57.0, PI * 1.06, TAU - PI * 0.06, Stroke::new(4.0_f32, tone(0.22)));
            for m in [-1.0f32, 1.0] {
                p.rect(
                    Rect::from_center_size(at(46.0 * m, 27.0), vec2(20.0, 54.0)),
                    Rounding::same(9.0),
                    shade(0.4),
                    Stroke::NONE,
                );
                let cup = Rect::from_center_size(at(60.0 * m, 27.0), vec2(26.0, 64.0));
                p.rect(cup, Rounding::same(13.0), tone(0.08), edge);
                p.rect_filled(
                    Rect::from_center_size(at(63.0 * m, 27.0), vec2(4.0, 26.0)),
                    Rounding::same(2.0),
                    pal.primary,
                );
            }
        }
        Kind::Speaker => {
            let body = Rect::from_center_size(at(0.0, 2.0), vec2(86.0, 118.0));
            p.rect(body, Rounding::same(22.0), tone(0.05), edge);
            p.circle(at(0.0, 20.0), 29.0, shade(0.5), Stroke::new(3.0_f32, tone(0.2)));
            p.circle(at(0.0, 20.0), 11.0, shade(0.2), Stroke::new(1.5_f32, pal.primary));
            p.circle(at(0.0, -32.0), 13.0, shade(0.5), Stroke::new(2.0_f32, tone(0.2)));
            p.circle_filled(at(0.0, -32.0), 4.5, shade(0.1));
        }
        Kind::Mic => {
            for m in [-1.0f32, 1.0] {
                let b = Rect::from_center_size(at(58.0 * m, 8.0), vec2(42.0, 62.0));
                p.rect(b, Rounding::same(13.0), tone(0.08), edge);
                for i in 0..3 {
                    for j in 0..3 {
                        p.circle_filled(
                            at(58.0 * m + (j as f32 - 1.0) * 7.0, -9.0 + i as f32 * 7.0),
                            1.7,
                            dark_part,
                        );
                    }
                }
                p.circle_filled(at(58.0 * m, 27.0), 3.4, pal.primary);
            }
            let rx = Rect::from_center_size(at(0.0, 2.0), vec2(56.0, 78.0));
            p.rect(rx, Rounding::same(14.0), tone(0.14), edge);
            let screen = Rect::from_center_size(at(0.0, -9.0), vec2(40.0, 38.0));
            p.rect_filled(screen, Rounding::same(7.0), dark_part);
            for (i, h) in [9.0f32, 17.0, 12.0, 21.0, 8.0].into_iter().enumerate() {
                let x = (i as f32 - 2.0) * 7.0;
                let q = |y: f32| -> Pos2 { at(x, -9.0 + y) };
                p.line_segment([q(-h / 2.0), q(h / 2.0)], Stroke::new(3.0_f32, pal.primary));
            }
        }
    }
}
