//! Options of the connected device that live in the app, and about.

use eframe::egui::{self, vec2, Ui};

use crate::app::{Act, Acts, Draft};
use crate::config::{Config, ThemeMode};
use crate::model::{Kind, Model};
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
    separator(ui);
    if let Some(v) = toggle(
        ui,
        "Connection popup",
        "Shows the battery level when the device connects",
        Some(cfg.popup),
    ) {
        cfg.popup = v;
        acts.push(Act::SaveConfig);
    }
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
