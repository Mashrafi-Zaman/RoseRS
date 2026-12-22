//! Material 3 Expressive theme system shared with SplendidRS
//! (embedded Roboto fonts, exact palettes, morphing pills, sliding theme switcher,
//! chunky sliders, animated switches, and floating toast notifications).

pub mod art;
pub mod icons;
pub mod kit;
pub mod toast;

use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};

use eframe::egui::{
    self, Color32, FontData, FontDefinitions, FontFamily, FontId, Pos2, Rect, RichText, Rounding,
    Sense, Stroke, Vec2,
};

use crate::config::ThemeMode;
use crate::system::{apply_dwm_titlebar_theme, system_prefers_dark_mode};

const FONT_ROBOTO_REGULAR: &[u8] = include_bytes!("../../assets/fonts/Roboto-Regular.ttf");
const FONT_ROBOTO_MEDIUM: &[u8] = include_bytes!("../../assets/fonts/Roboto-Medium.ttf");
const FONT_ROBOTO_BOLD: &[u8] = include_bytes!("../../assets/fonts/Roboto-Bold.ttf");

static IS_DARK: AtomicBool = AtomicBool::new(true);
static STYLE_INITIALIZED: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub is_dark: bool,
    pub surface: Color32,
    pub surface_container_low: Color32,
    pub surface_container: Color32,
    pub surface_container_high: Color32,
    pub surface_container_highest: Color32,
    pub primary: Color32,
    pub on_primary: Color32,
    pub primary_container: Color32,
    pub on_primary_container: Color32,
    pub outline: Color32,
    pub outline_variant: Color32,
    pub on_surface: Color32,
    pub on_surface_variant: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
    pub error_container: Color32,
    pub card_shadow: Color32,
}

pub const DARK_PALETTE: Palette = Palette {
    is_dark: true,
    surface: Color32::from_rgb(16, 18, 24),
    surface_container_low: Color32::from_rgb(22, 25, 34),
    surface_container: Color32::from_rgb(28, 32, 43),
    surface_container_high: Color32::from_rgb(38, 43, 58),
    surface_container_highest: Color32::from_rgb(51, 58, 77),
    primary: Color32::from_rgb(79, 140, 255),
    on_primary: Color32::WHITE,
    primary_container: Color32::from_rgb(30, 53, 94),
    on_primary_container: Color32::from_rgb(214, 229, 255),
    outline: Color32::from_rgb(122, 130, 152),
    outline_variant: Color32::from_rgb(49, 55, 74),
    on_surface: Color32::from_rgb(240, 243, 249),
    on_surface_variant: Color32::from_rgb(168, 176, 196),
    success: Color32::from_rgb(52, 211, 153),
    warning: Color32::from_rgb(251, 191, 36),
    danger: Color32::from_rgb(248, 113, 113),
    error_container: Color32::from_rgb(96, 30, 36),
    card_shadow: Color32::from_rgba_premultiplied(0, 0, 0, 52),
};

pub const LIGHT_PALETTE: Palette = Palette {
    is_dark: false,
    surface: Color32::from_rgb(244, 246, 250),
    surface_container_low: Color32::from_rgb(234, 238, 245),
    surface_container: Color32::from_rgb(255, 255, 255),
    surface_container_high: Color32::from_rgb(225, 230, 240),
    surface_container_highest: Color32::from_rgb(203, 213, 228),
    primary: Color32::from_rgb(29, 78, 216),
    on_primary: Color32::WHITE,
    primary_container: Color32::from_rgb(191, 219, 254),
    on_primary_container: Color32::from_rgb(15, 38, 99),
    outline: Color32::from_rgb(94, 103, 125),
    outline_variant: Color32::from_rgb(197, 205, 220),
    on_surface: Color32::from_rgb(20, 25, 35),
    on_surface_variant: Color32::from_rgb(77, 85, 104),
    success: Color32::from_rgb(5, 150, 105),
    warning: Color32::from_rgb(180, 105, 8),
    danger: Color32::from_rgb(220, 38, 38),
    error_container: Color32::from_rgb(254, 226, 226),
    card_shadow: Color32::from_rgba_premultiplied(1, 2, 3, 22),
};

#[inline]
pub fn palette() -> Palette {
    if IS_DARK.load(Ordering::Relaxed) {
        DARK_PALETTE
    } else {
        LIGHT_PALETTE
    }
}

pub fn color_lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| -> u8 { (x as f32 + (y as f32 - x as f32) * t).round() as u8 };
    Color32::from_rgba_unmultiplied(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
        mix(a.a(), b.a()),
    )
}

pub fn font_bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

pub fn font_medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("medium".into()))
}

pub fn font_regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn font_mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

pub fn display_text(text: &str, size: f32, color: Color32) -> RichText {
    RichText::new(text).font(font_bold(size)).color(color)
}

pub fn medium_text(text: &str, size: f32, color: Color32) -> RichText {
    RichText::new(text).font(font_medium(size)).color(color)
}

pub fn body_text(text: &str, size: f32, color: Color32) -> RichText {
    RichText::new(text).font(font_regular(size)).color(color)
}

pub fn mono_text(text: &str, size: f32, color: Color32) -> RichText {
    RichText::new(text).font(font_mono(size)).color(color)
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "roboto_regular".to_owned(),
        FontData::from_static(FONT_ROBOTO_REGULAR),
    );
    fonts.font_data.insert(
        "roboto_medium".to_owned(),
        FontData::from_static(FONT_ROBOTO_MEDIUM),
    );
    fonts.font_data.insert(
        "roboto_bold".to_owned(),
        FontData::from_static(FONT_ROBOTO_BOLD),
    );
    if let Ok(bytes) = fs::read("C:\\Windows\\Fonts\\consola.ttf") {
        fonts
            .font_data
            .insert("consolas".to_owned(), FontData::from_owned(bytes));
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .insert(0, "consolas".to_owned());
    }

    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "roboto_regular".to_owned());
    fonts.families.insert(
        FontFamily::Name("medium".into()),
        vec!["roboto_medium".to_owned(), "roboto_regular".to_owned()],
    );
    fonts.families.insert(
        FontFamily::Name("bold".into()),
        vec!["roboto_bold".to_owned(), "roboto_medium".to_owned()],
    );

    ctx.set_fonts(fonts);
}

pub fn sync_theme(ctx: &egui::Context, mode: ThemeMode) -> Palette {
    let effective_dark = match mode {
        ThemeMode::Dark => true,
        ThemeMode::Light => false,
        ThemeMode::System => system_prefers_dark_mode(),
    };
    let prev = IS_DARK.swap(effective_dark, Ordering::Relaxed);
    let first = !STYLE_INITIALIZED.swap(true, Ordering::Relaxed);
    let p = if effective_dark {
        DARK_PALETTE
    } else {
        LIGHT_PALETTE
    };
    if !first && prev == effective_dark {
        return p;
    }
    apply_dwm_titlebar_theme(effective_dark);

    let mut style = (*ctx.style()).clone();
    style.interaction.selectable_labels = false;
    style.spacing.item_spacing = Vec2::new(8.0, 6.0);
    style.spacing.button_padding = Vec2::new(16.0, 7.0);
    style.spacing.window_margin = egui::Margin::same(20.0);
    style.animation_time = 0.14;

    let mut visuals = if effective_dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.panel_fill = p.surface;
    visuals.window_fill = p.surface_container;
    visuals.extreme_bg_color = p.surface_container_low;
    visuals.faint_bg_color = p.surface_container;
    visuals.override_text_color = Some(p.on_surface);
    visuals.window_rounding = Rounding::same(20.0);
    visuals.window_stroke = Stroke::new(1.0_f32, p.outline_variant);
    visuals.window_shadow = egui::epaint::Shadow {
        offset: Vec2::new(0.0, 8.0),
        blur: 24.0,
        spread: 0.0,
        color: p.card_shadow,
    };
    visuals.popup_shadow = egui::epaint::Shadow {
        offset: Vec2::new(0.0, 4.0),
        blur: 14.0,
        spread: 0.0,
        color: p.card_shadow,
    };
    visuals.widgets.noninteractive.bg_fill = p.surface_container;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.on_surface);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.outline_variant);
    visuals.widgets.noninteractive.rounding = Rounding::same(12.0);
    visuals.widgets.inactive.bg_fill = p.surface_container_high;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.on_surface);
    visuals.widgets.inactive.bg_stroke = Stroke::NONE;
    visuals.widgets.inactive.rounding = Rounding::same(12.0);
    visuals.widgets.hovered.bg_fill = p.surface_container_highest;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.on_surface);
    visuals.widgets.hovered.bg_stroke = Stroke::NONE;
    visuals.widgets.hovered.rounding = Rounding::same(12.0);
    visuals.widgets.active.bg_fill = p.primary;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.on_primary);
    visuals.widgets.active.rounding = Rounding::same(12.0);
    visuals.selection.bg_fill = p.primary_container;
    visuals.selection.stroke = Stroke::new(1.0_f32, p.on_primary_container);

    style.visuals = visuals;
    ctx.set_style(style);
    p
}

/// Very soft: cards should look lifted, not outlined twice.
fn card_shadow() -> Color32 {
    if palette().is_dark {
        Color32::from_black_alpha(40)
    } else {
        Color32::from_rgba_unmultiplied(40, 60, 110, 16)
    }
}

pub fn m3_card_frame(padding: f32) -> egui::Frame {
    let p = palette();
    egui::Frame::none()
        .fill(p.surface_container)
        .stroke(Stroke::new(1.0_f32, p.outline_variant))
        .rounding(Rounding::same(20.0))
        .shadow(egui::epaint::Shadow {
            offset: Vec2::new(0.0, 2.0),
            blur: 10.0,
            spread: 0.0,
            color: card_shadow(),
        })
        .inner_margin(egui::Margin::same(padding))
}

pub fn hand_on_hover(resp: &egui::Response) {
    if resp.hovered() && resp.enabled() {
        resp.ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
    }
}

pub struct ClickButton<'a>(egui::Button<'a>, Vec2);

impl egui::Widget for ClickButton<'_> {
    fn ui(self, ui: &mut egui::Ui) -> egui::Response {
        // Centres the label whatever the direction of the surrounding layout.
        let layout = egui::Layout::centered_and_justified(egui::Direction::TopDown);
        let resp = ui.allocate_ui_with_layout(self.1, layout, |ui| self.0.ui(ui)).inner;
        if resp.sense.click {
            hand_on_hover(&resp);
        }
        resp
    }
}

pub fn m3_filled_button(label: &str, min_size: Vec2, enabled: bool) -> ClickButton<'_> {
    let p = palette();
    let (fill, fg) = if enabled {
        (p.primary, p.on_primary)
    } else {
        (p.surface_container_high, p.outline)
    };
    ClickButton(
        egui::Button::new(medium_text(label, 12.8, fg))
            .fill(fill)
            .stroke(Stroke::NONE)
            .rounding(Rounding::same(min_size.y * 0.5))
            .sense(if enabled { Sense::click() } else { Sense::hover() })
            .min_size(min_size),
        min_size,
    )
}

#[allow(dead_code)]
pub fn m3_tonal_button(label: &str, min_size: Vec2, enabled: bool) -> ClickButton<'_> {
    let p = palette();
    let (fill, fg) = if enabled {
        (p.primary_container, p.on_primary_container)
    } else {
        (p.surface_container_high, p.outline)
    };
    ClickButton(
        egui::Button::new(medium_text(label, 12.8, fg))
            .fill(fill)
            .stroke(Stroke::NONE)
            .rounding(Rounding::same(min_size.y * 0.5))
            .sense(if enabled { Sense::click() } else { Sense::hover() })
            .min_size(min_size),
        min_size,
    )
}

#[allow(dead_code)]
pub fn m3_danger_button(label: &str, min_size: Vec2, enabled: bool) -> ClickButton<'_> {
    let p = palette();
    let (fill, fg) = if enabled {
        (
            if p.is_dark {
                Color32::from_rgb(204, 52, 60)
            } else {
                p.danger
            },
            Color32::WHITE,
        )
    } else {
        (p.surface_container_high, p.outline)
    };
    ClickButton(
        egui::Button::new(medium_text(label, 12.8, fg))
            .fill(fill)
            .stroke(Stroke::NONE)
            .rounding(Rounding::same(min_size.y * 0.5))
            .sense(if enabled { Sense::click() } else { Sense::hover() })
            .min_size(min_size),
        min_size,
    )
}

/// Animated **vertical** Light / Dark / System theme selector (exact match to LiteCleaner)
pub fn m3_vertical_theme_selector(
    ui: &mut egui::Ui,
    mode: &mut ThemeMode,
    draw_sun: impl FnOnce(&mut egui::Ui, Color32),
    draw_moon: impl FnOnce(&mut egui::Ui, Color32, Color32),
    draw_monitor: impl FnOnce(&mut egui::Ui, Color32),
) -> bool {
    let p = palette();
    let w = 94.0;
    let seg_h = 26.0;
    let pad = 3.0;
    let total_h = seg_h * 3.0 + pad * 2.0;

    let (track_r, _) = ui.allocate_exact_size(Vec2::new(w, total_h), Sense::hover());
    ui.painter().rect(
        track_r,
        Rounding::same(14.0),
        p.surface_container,
        Stroke::new(1.0_f32, p.outline_variant),
    );

    let target_idx = match *mode {
        ThemeMode::Light => 0.0,
        ThemeMode::Dark => 1.0,
        ThemeMode::System => 2.0,
    };
    let anim_id = ui.make_persistent_id("m3_theme_vertical_pill");
    let anim_idx = ui.ctx().animate_value_with_time(anim_id, target_idx, 0.16);
    let pill_w = w - pad * 2.0;
    let pill_r = Rect::from_min_size(
        Pos2::new(track_r.left() + pad, track_r.top() + pad + anim_idx * seg_h),
        Vec2::new(pill_w, seg_h),
    );
    ui.painter()
        .rect_filled(pill_r, Rounding::same(seg_h * 0.5), p.primary_container);

    let mut changed = false;
    let mut sun_fn = Some(draw_sun);
    let mut moon_fn = Some(draw_moon);
    let mut mon_fn = Some(draw_monitor);

    for (i, (val, label)) in [
        (ThemeMode::Light, "Light"),
        (ThemeMode::Dark, "Dark"),
        (ThemeMode::System, "System"),
    ]
    .into_iter()
    .enumerate()
    {
        let seg_r = Rect::from_min_size(
            Pos2::new(track_r.left() + pad, track_r.top() + pad + (i as f32) * seg_h),
            Vec2::new(pill_w, seg_h),
        );
        let resp = ui.interact(seg_r, anim_id.with(i), Sense::click());
        hand_on_hover(&resp);
        let active_t = (1.0 - (anim_idx - i as f32).abs()).clamp(0.0, 1.0);
        let fg = color_lerp(p.on_surface_variant, p.on_primary_container, active_t);
        let cutout = color_lerp(p.surface_container, p.primary_container, active_t);

        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(seg_r.shrink2(Vec2::new(10.0, 0.0)))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        match val {
            ThemeMode::Light => {
                if let Some(f) = sun_fn.take() {
                    f(&mut child, fg);
                }
            }
            ThemeMode::Dark => {
                if let Some(f) = moon_fn.take() {
                    f(&mut child, fg, cutout);
                }
            }
            ThemeMode::System => {
                if let Some(f) = mon_fn.take() {
                    f(&mut child, fg);
                }
            }
        }
        child.add_space(6.0);
        child.label(medium_text(label, 11.8, fg));

        if resp.clicked() && *mode != val {
            *mode = val;
            changed = true;
        }
    }

    changed
}

/// Animated Material 3 Switch (52x30 track, sliding morphing thumb — exact match to nacodex-rust)
pub fn m3_switch(ui: &mut egui::Ui, checked: &mut bool) -> bool {
    let p = palette();
    let enabled = ui.is_enabled();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(50.0, 28.0), Sense::click());
    if enabled {
        hand_on_hover(&resp);
        if resp.clicked() {
            *checked = !*checked;
        }
    }

    let t = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("sw"), *checked, 0.14);
    let track_fill = color_lerp(p.surface_container_highest, p.primary, t);
    let track_stroke = if t < 0.99 {
        Stroke::new(1.5_f32, color_lerp(p.outline, Color32::TRANSPARENT, t))
    } else {
        Stroke::NONE
    };
    let thumb_fill = color_lerp(p.outline, p.on_primary, t);
    let thumb_r = 7.5 + 3.0 * t;
    let thumb_x = rect.left() + 14.0 + (rect.width() - 28.0) * t;

    let alpha_mul = if enabled { 1.0 } else { 0.45 };
    let apply_alpha = |c: Color32| {
        if enabled {
            c
        } else {
            Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (c.a() as f32 * alpha_mul) as u8)
        }
    };

    ui.painter().rect(
        rect,
        Rounding::same(14.0),
        apply_alpha(track_fill),
        Stroke::new(track_stroke.width, apply_alpha(track_stroke.color)),
    );
    ui.painter().circle_filled(
        Pos2::new(thumb_x, rect.center().y),
        thumb_r,
        apply_alpha(thumb_fill),
    );

    enabled && resp.clicked()
}

/// Animated Material 3 Expressive Chunky Slider (14px rounded track + morphing pill handle)
pub fn m3_chunky_slider(
    ui: &mut egui::Ui,
    value: &mut f32,
    min: f32,
    max: f32,
    step: f32,
    width: f32,
    accent: Color32,
) -> bool {
    let p = palette();
    let (area, resp) = ui.allocate_exact_size(Vec2::new(width, 30.0), Sense::click_and_drag());
    let track_h = 14.0;
    let track_rect = Rect::from_center_size(area.center(), Vec2::new(width, track_h));
    let span = (max - min).max(0.0001);
    let usable_w = (width - 8.0).max(1.0);
    let frac = ((*value - min) / span).clamp(0.0, 1.0);
    let handle_x = track_rect.left() + 4.0 + frac * usable_w;

    let active_t = ui.ctx().animate_bool_with_time(
        resp.id.with("sl_act"),
        resp.hovered() || resp.dragged(),
        0.10,
    );
    let handle_w = 5.0 + 2.5 * active_t;
    let handle_h = 24.0 + 4.0 * active_t;

    let active_right = (handle_x - (handle_w * 0.5 + 3.0)).max(track_rect.left());
    if active_right > track_rect.left() + 2.0 {
        let active_rect = Rect::from_min_max(
            track_rect.min,
            Pos2::new(active_right, track_rect.bottom()),
        );
        ui.painter()
            .rect_filled(active_rect, Rounding::same(7.0), accent);
    }

    let inactive_left = (handle_x + (handle_w * 0.5 + 3.0)).min(track_rect.right());
    if track_rect.right() > inactive_left + 2.0 {
        let inactive_rect = Rect::from_min_max(
            Pos2::new(inactive_left, track_rect.top()),
            track_rect.max,
        );
        ui.painter()
            .rect_filled(inactive_rect, Rounding::same(7.0), p.surface_container_highest);
        if track_rect.right() - inactive_left > 14.0 {
            ui.painter().circle_filled(
                Pos2::new(track_rect.right() - 6.0, track_rect.center().y),
                2.2,
                accent,
            );
        }
    }

    let handle_rect = Rect::from_center_size(
        Pos2::new(handle_x, track_rect.center().y),
        Vec2::new(handle_w, handle_h),
    );
    ui.painter()
        .rect_filled(handle_rect, Rounding::same(handle_w * 0.5), accent);

    if resp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    } else if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
    }

    let mut changed = false;
    if resp.dragged() || resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let t = ((pos.x - track_rect.left()) / width).clamp(0.0, 1.0);
            let raw = min + t * span;
            let snapped = ((raw / step).round() * step).clamp(min, max);
            if (*value - snapped).abs() > 1e-6 {
                *value = snapped;
                changed = true;
            }
        }
    }
    changed
}

