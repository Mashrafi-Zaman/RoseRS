//! Options of the connected device that live in the app, and about.

use eframe::egui::{self, vec2, Ui};

use crate::app::{Act, Acts, Draft};
use crate::config::{Config, ThemeMode};
use crate::model::{Kind, Model};
use crate::pictures;
use crate::ui::icons::Icon;
use crate::ui::kit::*;
use crate::ui::*;

/// The connected device.
pub struct Device<'a> {
    pub model: &'static Model,
    /// Bluetooth address, the key for everything stored about it.
    pub key: String,
    /// Its own Bluetooth name.
    pub own_name: &'a str,
}

pub fn show(ui: &mut Ui, cfg: &mut Config, dev: Option<Device>, draft: &mut Draft, acts: &Acts) {
    card(ui, |ui| {
        section(ui, Icon::Theme, "Appearance", "System follows the Windows color mode");
        let modes = [ThemeMode::Light, ThemeMode::Dark, ThemeMode::System];
        let sel = modes.iter().position(|m| *m == cfg.theme_mode);
        if let Some(i) = choices(ui, "theme", &["Light", "Dark", "System"], sel, 3) {
            cfg.theme_mode = modes[i];
            acts.push(Act::SaveConfig);
        }
    });
    card(ui, |ui| {
        section(ui, Icon::Device(Kind::Tws), "Connection popup", "Shows the battery level when a device connects");
        let about = "At the bottom of the window, or of the screen while RoseRS is minimised";
        if let Some(v) = toggle(ui, "While RoseRS is open", about, Some(cfg.popup)) {
            cfg.popup = v;
            acts.push(Act::SaveConfig);
        }
        separator(ui);
        let about = "Only the popup opens, at the bottom of the screen. A small helper without a window starts with Windows for this.";
        if let Some(v) = toggle(ui, "While RoseRS is closed", about, Some(cfg.watches())) {
            cfg.set_watches(v);
            acts.push(Act::Watch);
        }
    });
    card(ui, |ui| match dev {
        Some(d) => personal(ui, cfg, &d, draft, acts),
        None => section(ui, Icon::Info, "Personalization", "Connect a device to change its name and alerts"),
    });
    card(ui, |ui| {
        section(ui, Icon::Info, "About", "");
        fact(ui, "Version", env!("CARGO_PKG_VERSION"));
        separator(ui);
        row(
            ui,
            "Unofficial app",
            "RoseRS is an independent project. It is not made or supported by ROSESELSA or ROSE Technics.",
            4.0,
            |_| {},
        );
    });
}

fn personal(ui: &mut Ui, cfg: &mut Config, d: &Device, draft: &mut Draft, acts: &Acts) {
    section(ui, Icon::Device(d.model.kind), "Personalization", d.own_name);
    row(ui, "Nickname", "How this app calls the device", 270.0, |ui| {
        let now = cfg.names.get(&d.key).cloned().unwrap_or_else(|| d.own_name.to_owned());
        let text = draft.nick.get_or_insert_with(|| now.clone());
        let name = text.trim().to_owned();
        let ready = !name.is_empty() && name != now;
        let hit = ui.add(m3_filled_button("Save", vec2(74.0, 32.0), ready)).clicked();
        let edit = ui.add(text_field(text, "Enter a nickname", 160.0));
        let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if ready && (hit || enter) {
            if name == d.own_name {
                cfg.names.remove(&d.key);
            } else {
                cfg.names.insert(d.key.clone(), name.clone());
            }
            draft.nick = None;
            acts.push(Act::Renamed);
        }
    });
    colors(ui, cfg, d, acts);
    if d.model.kind == Kind::Tws && d.model.noise.as_ref().is_some_and(|n| n.modes.iter().any(|x| x == "anc")) {
        separator(ui);
        if let Some(v) = toggle(
            ui,
            "Allow single-earbud ANC",
            "Noise cancelling normally needs both earphones out of the case",
            Some(cfg.single_anc.contains(&d.key)),
        ) {
            if v {
                cfg.single_anc.insert(d.key.clone());
            } else {
                cfg.single_anc.remove(&d.key);
            }
            acts.push(Act::SaveConfig);
        }
    }
    if let Some(id) = &d.model.cmiit {
        separator(ui);
        fact(ui, "CMIIT ID", id);
    }
    separator(ui);
    fact(ui, "MAC address", &d.key);
}

/// The colours there are product pictures of.
fn colors(ui: &mut Ui, cfg: &mut Config, d: &Device, acts: &Acts) {
    let list = pictures::colors(d.model);
    if list.len() < 2 {
        return;
    }
    let now = pictures::color_of(d.model, &d.key);
    separator(ui);
    // Models with many colours get more lines, so the title keeps its room.
    const SIZE: egui::Vec2 = vec2(64.0, 52.0);
    const GAP: f32 = 8.0;
    let step = SIZE + vec2(GAP, GAP);
    let cols = ((ui.available_width() * 0.62 / step.x) as usize).clamp(1, list.len());
    let lines = list.len().div_ceil(cols);
    let all = vec2(step.x * cols as f32 - GAP, step.y * lines as f32 - GAP);
    row_sized(ui, "Color", "Picture of the device in this app", all, |ui| {
        let p = palette();
        let start = ui.max_rect().right_center() - vec2(all.x, all.y / 2.0);
        for (i, id) in list.iter().enumerate() {
            let at = start + vec2(step.x * (i % cols) as f32, step.y * (i / cols) as f32);
            let r = egui::Rect::from_min_size(at, SIZE);
            let resp = ui.interact(r, ui.id().with(("color", i)), egui::Sense::click());
            hand_on_hover(&resp);
            let on = now.as_ref() == Some(id);
            let line = if on { p.primary } else { p.outline_variant };
            let fill = if on || resp.hovered() { p.surface_container_highest } else { p.surface_container_high };
            ui.painter().rect(r, 14.0, fill, egui::Stroke::new(if on { 2.0_f32 } else { 1.0 }, line));
            pictures::draw_color(ui.painter(), id, r.shrink(8.0));
            if resp.clicked() && !on {
                cfg.colors.insert(d.key.clone(), id.clone());
                acts.push(Act::SaveConfig);
            }
        }
    });
}
