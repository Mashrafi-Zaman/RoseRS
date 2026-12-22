//! Shown while no device is connected.

use eframe::egui::{self, vec2, Align, Layout, Rounding, Sense, Ui};

use crate::app::{Act, Acts, Draft};
use crate::link::{mac_text, Found};
use crate::model::{models, Kind, Model};
use crate::ui::icons::{paint, Icon};
use crate::ui::kit::*;
use crate::ui::*;

pub struct View<'a> {
    pub devices: &'a [(Found, Option<&'static Model>)],
    pub radio: Option<bool>,
    pub connecting: Option<&'a str>,
    pub waiting: Option<&'a str>,
    pub error: Option<&'a str>,
}

fn catalogue() -> (Vec<&'static Model>, Vec<String>) {
    let mut list: Vec<_> = models().iter().filter(|m| m.supported()).collect();
    list.sort_by_key(|m| (m.generic || m.id == "RS_COMMON", m.title().to_lowercase()));
    let names = list.iter().map(|m| m.title()).collect();
    (list, names)
}

pub fn show(ui: &mut Ui, v: View, draft: &mut Draft, acts: &Acts) {
    let p = palette();
    let (list, names) = catalogue();
    card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                heading(ui, "Your devices", "Paired audio devices and ROSE devices nearby");
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(m3_tonal_button("Bluetooth settings", vec2(150.0, 34.0), true))
                    .clicked()
                {
                    crate::system::open_bluetooth_settings();
                }
            });
        });
        let note = match (v.radio, v.connecting) {
            (Some(false), _) => Some((
                "Bluetooth is off. Turn it on in Windows to see your devices.".to_owned(),
                p.warning,
            )),
            (_, Some(n)) => Some((format!("Connecting to {n}…"), p.primary)),
            _ => match (v.error, v.waiting) {
                (Some(e), _) => Some((e.to_owned(), p.warning)),
                (None, Some(w)) => {
                    Some((format!("{w} connects by itself when it is on and in range."), p.primary))
                }
                _ => None,
            },
        };
        if let Some((text, col)) = note {
            banner(ui, &text, col);
            ui.add_space(8.0);
        }
        if v.devices.is_empty() {
            empty_note(
                ui,
                "No devices yet",
                "Pair your earphones or speaker in Windows Bluetooth settings, or switch the device on.",
            );
        }
        for (i, (d, model)) in v.devices.iter().enumerate() {
            if i > 0 {
                separator(ui);
            }
            device_row(ui, d, *model, &list, &names, v.connecting.is_some(), acts);
        }
    });
    card(ui, |ui| {
        row(
            ui,
            "Explore another model",
            "Opens every screen of a model with a pretend device. Nothing is sent over Bluetooth.",
            340.0,
            |ui| {
                let pick = draft.preview.and_then(|i| list.get(i));
                if ui.add(m3_filled_button("Open", vec2(84.0, 34.0), pick.is_some())).clicked() {
                    if let Some(m) = pick {
                        acts.push(Act::Preview(m));
                    }
                }
                if let Some(i) =
                    dropdown(ui, "preview", &names, draft.preview, "Choose a model", 236.0)
                {
                    draft.preview = Some(i);
                }
            },
        );
    });
}

fn device_row(
    ui: &mut Ui,
    d: &Found,
    model: Option<&'static Model>,
    list: &[&'static Model],
    names: &[String],
    busy: bool,
    acts: &Acts,
) {
    let p = palette();
    let key = d.bt_mac.or(d.ble_mac).unwrap_or(0);
    ui.horizontal(|ui| {
        ui.set_min_height(58.0);
        let (chip, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
        let kind = model.map_or(Kind::Head, |m| m.kind);
        ui.painter().rect_filled(chip, Rounding::same(13.0), p.surface_container_high);
        paint(
            ui.painter(),
            Icon::Device(kind),
            chip.center(),
            22.0,
            if model.is_some() { p.primary } else { p.on_surface_variant },
            p.surface_container_high,
        );
        ui.add_space(4.0);
        let status = match (d.active, d.paired) {
            (true, _) => "Connected to this PC",
            (_, true) => "Paired, not connected",
            _ => "Nearby, not paired",
        };
        let text_w = (ui.available_width() - 330.0).max(120.0);
        ui.allocate_ui_with_layout(vec2(text_w, 40.0), Layout::top_down(Align::Min), |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.add_space(3.0);
            ui.add(egui::Label::new(medium_text(&d.name, 13.4, p.on_surface)).truncate());
            ui.add(egui::Label::new(body_text(status, 11.6, p.on_surface_variant)).truncate())
                .on_hover_text(mac_text(key));
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .add(m3_filled_button("Connect", vec2(98.0, 34.0), model.is_some() && !busy))
                .clicked()
            {
                if let (Some(m), false) = (model, busy) {
                    acts.push(Act::Connect(d.clone(), m));
                }
            }
            let sel = model.and_then(|m| list.iter().position(|x| x.id == m.id));
            if let Some(i) = dropdown(ui, ("model", key), names, sel, "Choose the model", 210.0) {
                acts.push(Act::Connect(d.clone(), list[i]));
            }
        });
    });
}

pub fn banner(ui: &mut Ui, text: &str, col: eframe::egui::Color32) {
    let p = palette();
    egui::Frame::none()
        .fill(color_lerp(p.surface_container, col, 0.14))
        .rounding(Rounding::same(12.0))
        .inner_margin(egui::Margin::symmetric(14.0, 9.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(medium_text(text, 12.4, p.on_surface));
        });
}

fn empty_note(ui: &mut Ui, title: &str, text: &str) {
    let p = palette();
    ui.vertical_centered(|ui| {
        ui.add_space(26.0);
        let (r, _) = ui.allocate_exact_size(vec2(46.0, 46.0), Sense::hover());
        paint(ui.painter(), Icon::Search, r.center(), 38.0, p.on_surface_variant, p.surface);
        ui.add_space(8.0);
        ui.label(display_text(title, 14.5, p.on_surface));
        ui.label(body_text(text, 12.2, p.on_surface_variant));
        ui.add_space(26.0);
    });
}

/// Sound and Controls without a device.
pub fn empty(ui: &mut Ui) {
    card(ui, |ui| {
        empty_note(
            ui,
            "No device connected",
            "Connect a device on the Device page. Its settings then appear here.",
        );
    });
}
