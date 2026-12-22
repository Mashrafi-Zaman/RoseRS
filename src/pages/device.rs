//! Battery, noise control and the switches used most.

use eframe::egui::{vec2, Sense, Ui};

use crate::app::{Act, Acts, Conn};
use crate::link::Via;
use crate::model::{Codec, Kind, Model, Proto, Slot};
use crate::proto::*;
use crate::state::State;
use crate::ui::icons::Icon;
use crate::ui::kit::*;
use crate::ui::*;

/// Level value, name, and when to use it.
const ANC: [(u8, &str, &str); 3] = [
    (5, "Deep", "Strongest reduction, for planes and trains"),
    (3, "Moderate", "For streets and shops"),
    (1, "Light", "For home and the office"),
];
const TRANS: [(u8, &str, &str); 3] = [
    (5, "Standard", "Lets in the most of your surroundings"),
    (3, "Voice", "Less noise, clearer voices"),
    (1, "Comfort", "Lets in a little of your surroundings"),
];

pub fn show(ui: &mut Ui, c: &Conn, acts: &Acts) {
    let (m, s) = (c.model, &c.state);
    pair(ui, "hero", |ui| identity(ui, c, acts), |ui| status(ui, c));
    if m.mic {
        crate::pages::mic::overview(ui, &s.mic, acts);
    } else {
        settings(ui, m, s, acts);
    }
}

pub fn settings(ui: &mut Ui, m: &Model, s: &State, acts: &Acts) {
    if let Some(n) = &m.noise {
        if !m.generic || s.noise.is_some() {
            card(ui, |ui| noise(ui, m, n, s, acts));
        }
    }
    let rows = switches(m, s);
    if rows.is_empty() {
        return;
    }
    if rows.len() == 1 {
        card(ui, |ui| switch(ui, &rows[0], acts));
        return;
    }
    let half = rows.len().div_ceil(2);
    let column = |ui: &mut Ui, list: &[Switch]| {
        for (i, r) in list.iter().enumerate() {
            if i > 0 {
                separator(ui);
            }
            switch(ui, r, acts);
        }
    };
    pair(ui, "switches", |ui| column(ui, &rows[..half]), |ui| column(ui, &rows[half..]));
}

fn identity(ui: &mut Ui, c: &Conn, acts: &Acts) {
    let p = palette();
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 176.0), Sense::hover());
    art::device(ui.painter(), c.model.kind, r, p);
    ui.add_space(4.0);
    ui.vertical_centered(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.label(display_text(&c.name, 17.0, p.on_surface));
        let via = c.via.unwrap_or(Via::Preview);
        let sub = if via == Via::Preview {
            "Pretend device, for looking around".to_owned()
        } else if c.model.code.is_empty() {
            format!("Connected over {}", via.label())
        } else {
            format!("{} · connected over {}", c.model.code, via.label())
        };
        ui.label(body_text(&sub, 11.8, p.on_surface_variant));
        ui.add_space(8.0);
        let label = if via == Via::Preview { "Close preview" } else { "Disconnect" };
        if ui.add(m3_tonal_button(label, vec2(130.0, 32.0), true)).clicked() {
            acts.push(Act::Disconnect);
        }
    });
}

fn status(ui: &mut Ui, c: &Conn) {
    let (m, s) = (c.model, &c.state);
    heading(ui, "Battery", "");
    let cells: Vec<(&str, Option<Cell>)> = if m.mic {
        let b = &s.mic.battery;
        vec![("Receiver", b[0]), ("TX 1", b[1]), ("TX 2", b[2]), ("Dock", b[3])]
    } else {
        m.battery
            .iter()
            .map(|slot| match slot {
                Slot::L => ("Left", s.left),
                Slot::R => ("Right", s.right),
                Slot::C if m.kind == Kind::Tws => ("Case", s.case),
                // Headphones and speakers report their own level in one of the slots.
                Slot::C => ("Battery", s.case.or(s.left)),
            })
            .collect()
    };
    let n = cells.len().max(1) as f32;
    let w = (ui.available_width() / n).min(118.0).floor();
    centered(ui, w * n, |ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for (label, cell) in &cells {
            gauge(
                ui,
                vec2(w, 100.0),
                label,
                cell.and_then(|c| c.percent),
                cell.is_some_and(|c| c.charging),
            );
        }
    });
    if s.has_case && s.case_old {
        let text = if s.case.is_some() {
            "Last known case level. Put an earphone in the case to update it."
        } else {
            "Put an earphone in the case to see its level."
        };
        ui.vertical_centered(|ui| ui.label(body_text(text, 11.2, palette().on_surface_variant)));
    } else {
        ui.add_space(8.0);
    }
    separator(ui);
    fact(ui, "Connection", c.via.map_or("–", Via::label));
    separator(ui);
    fact(ui, "Firmware", s.firmware.as_deref().unwrap_or("–"));
    if let (Some(codec), false) = (s.codec, m.dongle) {
        separator(ui);
        fact(ui, "Audio codec", codec.label());
    }
    if m.dongle {
        separator(ui);
        fact(ui, "USB receiver firmware", s.dongle.as_deref().unwrap_or("–"));
    }
}

fn noise(ui: &mut Ui, m: &Model, spec: &crate::model::NoiseSpec, s: &State, acts: &Acts) {
    let p = palette();
    heading(ui, "Noise control", "");
    let modes: Vec<(NoiseMode, Icon, &str)> = spec
        .modes
        .iter()
        .map(|x| match x.as_str() {
            "anc" => (NoiseMode::Anc, Icon::Anc, "Noise cancelling"),
            "wind" => (NoiseMode::Wind, Icon::Wind, "Wind reduction"),
            "trans" => (NoiseMode::Trans, Icon::Trans, "Transparency"),
            _ => (NoiseMode::Normal, Icon::Normal, "Off"),
        })
        .collect();
    let items: Vec<_> = modes.iter().map(|(_, i, l)| (*i, *l)).collect();
    // Adaptive and extreme are kinds of noise cancelling.
    let shown = s.noise.map(|n| match n {
        NoiseMode::Adaptive | NoiseMode::Extreme | NoiseMode::AdaptiveDynamic => NoiseMode::Anc,
        n => n,
    });
    let sel = modes.iter().position(|(n, ..)| Some(*n) == shown);
    if let Some(i) = tiles(ui, "noise", &items, sel) {
        if Some(modes[i].0) != s.noise {
            acts.send(Cmd::Noise(modes[i].0));
        }
    }
    let levels = |have: &[u8], all: &[(u8, &'static str, &'static str); 3]| -> Vec<_> {
        all.iter().filter(|l| have.contains(&l.0)).copied().collect()
    };
    let (list, value, title) = match shown {
        Some(NoiseMode::Anc) => (levels(&spec.anc, &ANC), s.anc_level, "Strength"),
        Some(NoiseMode::Trans) => (levels(&spec.trans, &TRANS), s.trans_level, "Transparency level"),
        _ => (Vec::new(), None, ""),
    };
    if !list.is_empty() {
        ui.add_space(8.0);
        ui.label(medium_text(title, 12.4, p.on_surface));
        ui.add_space(2.0);
        let names: Vec<&str> = list.iter().map(|l| l.1).collect();
        let sel = list.iter().position(|l| Some(l.0) == value);
        if let Some(i) = choices(ui, ("level", title), &names, sel, list.len()) {
            acts.send(if title == "Strength" {
                Cmd::AncLevel(list[i].0)
            } else {
                Cmd::TransLevel(list[i].0)
            });
        }
        if let Some(i) = sel {
            ui.add_space(2.0);
            ui.vertical_centered(|ui| {
                ui.label(body_text(list[i].2, 11.6, p.on_surface_variant));
            });
        }
    }
    let off = |raw: &Option<Vec<u8>>| match raw {
        Some(b) if !b.is_empty() => Cmd::Payload(b.clone()),
        _ => Cmd::Noise(NoiseMode::Normal),
    };
    let mut special = Vec::new();
    if m.adaptive.is_some() {
        special.push((
            NoiseMode::Adaptive,
            "Adaptive noise cancelling",
            "Follows the noise around you",
            off(&m.adaptive),
        ));
    }
    if m.adaptive_dynamic.is_some() {
        special.push((
            NoiseMode::AdaptiveDynamic,
            "Dynamic compensation",
            "Adjusts noise cancelling to your ear canal",
            off(&m.adaptive_dynamic),
        ));
    }
    if m.limit {
        special.push((
            NoiseMode::Extreme,
            "Extreme noise cancelling",
            "The strongest reduction. Uses more battery.",
            off(&None),
        ));
    }
    if !special.is_empty() {
        ui.add_space(8.0);
    }
    for (mode, title, sub, off) in special {
        separator(ui);
        let v = s.noise.map(|n| n == mode);
        if let Some(on) = toggle(ui, title, sub, v) {
            if on && mode == NoiseMode::Extreme {
                acts.ask(
                    title,
                    "Your device switches to its strongest noise reduction. The battery drains faster while it is on.".into(),
                    "Turn on",
                    Cmd::Noise(mode),
                );
            } else {
                acts.send(if on { Cmd::Noise(mode) } else { off });
            }
        }
    }
}

struct Switch {
    title: &'static str,
    sub: &'static str,
    value: Option<bool>,
    cmd: fn(bool) -> Cmd,
    /// Asked before the change, when it interrupts the sound.
    warn: Option<&'static str>,
}

fn switches(m: &Model, s: &State) -> Vec<Switch> {
    let coupled = m.codecs.contains(&Codec::Multi) || m.proto != Proto::V2;
    let all = [
        (m.game, Switch {
            title: "Game mode",
            sub: "Lower delay between picture and sound",
            value: s.game,
            cmd: Cmd::Game,
            warn: None,
        }),
        (m.dual, Switch {
            title: "Dual device connection",
            sub: "Stay connected to two devices at once",
            value: s.dual,
            cmd: Cmd::Dual,
            warn: coupled.then_some(
                "The device restarts to change this. It reconnects on its own after a few seconds.",
            ),
        }),
        (m.in_ear, Switch {
            title: "In-ear detection",
            sub: "Pauses when you take an earphone out",
            value: s.in_ear,
            cmd: Cmd::InEar,
            warn: None,
        }),
        (m.spatial_switch, Switch {
            title: "Spatial audio",
            sub: "Makes the sound feel wider",
            value: s.spatial_switch,
            cmd: Cmd::SpatialSwitch,
            warn: None,
        }),
        (m.head_control, Switch {
            title: "Head control",
            sub: "Answer calls with a nod",
            value: s.head_control,
            cmd: Cmd::HeadControl,
            warn: None,
        }),
        (m.hide_search, Switch {
            title: "Hide from search",
            sub: "Other devices can't find it while it is connected",
            value: s.hide_search,
            cmd: Cmd::HideSearch,
            warn: None,
        }),
    ];
    all.into_iter()
        .filter(|(have, sw)| *have && (!m.generic || sw.value.is_some()))
        .map(|x| x.1)
        .collect()
}

fn switch(ui: &mut Ui, r: &Switch, acts: &Acts) {
    if let Some(v) = toggle(ui, r.title, r.sub, r.value) {
        match r.warn {
            Some(w) => acts.ask(r.title, w.into(), "Continue", (r.cmd)(v)),
            None => acts.send((r.cmd)(v)),
        }
    }
}

