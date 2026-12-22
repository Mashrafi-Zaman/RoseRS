use eframe::egui::Ui;

use crate::app::{Act, Acts};
use crate::config::Config;
use crate::model::models;
use crate::ui::kit::*;

pub fn show(ui: &mut Ui, cfg: &mut Config, acts: &Acts) {
    card(ui, |ui| {
        heading(ui, "Connection", "");
        if let Some(v) = toggle(
            ui,
            "Connect automatically",
            "Connects to your last device when it is on, and again after it drops out",
            Some(cfg.auto_connect),
        ) {
            cfg.auto_connect = v;
            acts.push(Act::SaveConfig);
        }
        separator(ui);
        if let Some(v) = toggle(
            ui,
            "Low battery reminder",
            "Shows a message and flashes the taskbar button at 20%",
            Some(cfg.low_battery),
        ) {
            cfg.low_battery = v;
            acts.push(Act::SaveConfig);
        }
        separator(ui);
        let n = cfg.models.len();
        let sub = match n {
            0 => "You have not chosen a model by hand".to_owned(),
            1 => "1 device uses a model you chose by hand".to_owned(),
            n => format!("{n} devices use a model you chose by hand"),
        };
        row(ui, "Chosen models", &sub, 110.0, |ui| {
            let b = crate::ui::m3_tonal_button("Reset", eframe::egui::vec2(90.0, 32.0), n > 0);
            if ui.add_enabled(n > 0, b).clicked() {
                cfg.models.clear();
                acts.push(Act::SaveConfig);
            }
        });
    });
    card(ui, |ui| {
        heading(ui, "About", "");
        let count = models().iter().filter(|m| m.supported() && !m.generic).count() - 1;
        fact(ui, "Version", env!("CARGO_PKG_VERSION"));
        separator(ui);
        fact(ui, "Models built in", &count.to_string());
        separator(ui);
        row(
            ui,
            "Firmware updates",
            "RoseRS shows the firmware version but does not install updates. Use the official ROSELINK app for that.",
            4.0,
            |_| {},
        );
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
