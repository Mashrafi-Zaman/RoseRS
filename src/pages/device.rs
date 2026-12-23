//! Battery, noise control and the switches used most.

use eframe::egui::{self, vec2, Align, Layout, Rect, Sense, Ui, UiBuilder};

use crate::app::{Act, Acts, Conn};
use crate::link::Via;
use crate::model::{Codec, Kind, Model, NoiseSpec, Proto, Slot};
use crate::pictures::View;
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

/// Shown when a setting needs both earphones and one is missing or in the case.
pub const BOTH: &str = "Take both earphones out of the case first";

/// Some settings only work while both earphones are out of the case.
pub fn needs_both(m: &Model, s: &State) -> bool {
    m.kind == Kind::Tws && (s.left.is_some() || s.right.is_some()) && !s.both_out()
}

pub fn show(ui: &mut Ui, c: &Conn, one_ear: bool, acts: &Acts) {
    let (m, s) = (c.model, &c.state);
    hero(ui, c, acts);
    if m.mic {
        crate::pages::mic::overview(ui, &s.mic, acts);
    } else {
        settings(ui, m, s, one_ear, acts);
    }
}

/// `one_ear` allows noise cancelling with a single earphone.
pub fn settings(ui: &mut Ui, m: &Model, s: &State, one_ear: bool, acts: &Acts) {
    if let Some(n) = &m.noise {
        if !m.generic || s.noise.is_some() {
            card(ui, |ui| noise(ui, m, n, s, one_ear, acts));
        }
    }
    let list = switches(m, s);
    for two in list.chunks(2) {
        let w = if two.len() == 1 {
            ui.available_width()
        } else {
            ((ui.available_width() - GAP) / 2.0).floor()
        };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            for sw in two {
                switch(ui, w, sw, m, s, acts);
            }
        });
        ui.add_space(GAP - ui.spacing().item_spacing.y);
    }
}

fn hero(ui: &mut Ui, c: &Conn, acts: &Acts) {
    let p = palette();
    let (m, s) = (c.model, &c.state);
    card(ui, |ui| {
        let (top, _) = ui.allocate_exact_size(vec2(ui.available_width(), 148.0), Sense::hover());
        let split = top.left() + (top.width() * 0.42).min(300.0);
        art::device(ui.painter(), art::Art::Device(m, &c.key, View::Pair), top.with_max_x(split), p);
        let text = Rect::from_min_max(egui::pos2(split + 14.0, top.top() + 14.0), top.max);
        let mut side = ui.new_child(UiBuilder::new().max_rect(text).layout(Layout::top_down(Align::Min)));
        {
            let ui = &mut side;
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.add(egui::Label::new(display_text(&c.name, 20.0, p.on_surface)).truncate());
            let sub = if m.code.is_empty() || m.code == c.name { "Connected".to_owned() } else { m.code.clone() };
            ui.add(egui::Label::new(body_text(&sub, 12.2, p.on_surface_variant)).truncate());
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                if let Some(v) = &s.firmware {
                    pill_label(ui, &format!("Firmware {v}"));
                }
                if let (true, Some(v)) = (m.dongle, &s.dongle) {
                    pill_label(ui, &format!("USB receiver {v}"));
                }
                if let (false, Some(codec)) = (m.dongle, s.codec) {
                    pill_label(ui, codec.label());
                }
                pill_label(ui, c.via.map_or("Bluetooth", Via::label));
            });
            ui.add_space(8.0);
            if ui.add(m3_tonal_button("Disconnect", vec2(112.0, 32.0), true)).clicked() {
                acts.push(Act::Disconnect);
            }
        }
        ui.add_space(8.0);
        batteries(ui, m, s, acts);
    });
}

/// Every battery the device reports.
pub fn cells(m: &Model, s: &State) -> Vec<Battery> {
    let new = |mark, label, cell: Option<Cell>, old: bool| Battery {
        mark,
        label,
        percent: cell.and_then(|c| c.percent),
        charging: !old && cell.is_some_and(|c| c.charging),
        old,
    };
    if m.mic {
        let b = &s.mic.battery;
        return vec![
            new("RX", "Receiver", b[0], false),
            new("1", "Transmitter 1", b[1], false),
            new("2", "Transmitter 2", b[2], false),
            new("D", "Dock", b[3], false),
        ];
    }
    m.battery
        .iter()
        .map(|slot| match slot {
            Slot::L => new("L", "Left", s.left, false),
            Slot::R => new("R", "Right", s.right, false),
            Slot::C if m.kind == Kind::Tws => new("C", "Case", s.case, s.has_case && s.case_old),
            // Headphones and speakers report their own level in one of the slots.
            Slot::C => new("", "Battery", s.case.or(s.left), false),
        })
        .collect()
}

/// Battery tiles in one row.
pub fn batteries(ui: &mut Ui, m: &Model, s: &State, acts: &Acts) {
    let cells = cells(m, s);
    let n = cells.len().max(1) as f32;
    let gap = 10.0;
    let size = vec2(((ui.available_width() - gap * (n - 1.0)) / n).floor(), 62.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for c in cells {
            let r = battery(ui, size, &c);
            if s.has_case && c.label == "Case" {
                // The case only reports through an earphone inside it.
                let r = r.interact(eframe::egui::Sense::click()).on_hover_text("About the case battery");
                hand_on_hover(&r);
                if r.clicked() {
                    acts.push(Act::Tell("Case battery".into(), case_text(s)));
                }
            }
        }
    });
}

/// What is known about the charging case, and how to get a fresh level.
fn case_text(s: &State) -> String {
    let level = s.case.and_then(|c| c.percent);
    let time = s.case_time.as_ref().filter(|_| level.is_some()).map_or(String::new(), |t| format!("\nUpdated: {t}"));
    let known = match level {
        Some(p) if !s.case_old => {
            let plug = if s.case.is_some_and(|c| c.charging) { "\nThe case is charging" } else { "" };
            return format!("Level now: {p}%{plug}{time}");
        }
        Some(p) => format!("Last known level: {p}%"),
        None => "No level known yet".to_owned(),
    };
    format!(
        "{known}{time}\n\n\
         Put an earphone in the case. The level updates as soon as the earphones report it.\n\n\
         If it still doesn't update, the case may be empty. Charge it and try again."
    )
}

fn noise(ui: &mut Ui, m: &Model, spec: &NoiseSpec, s: &State, one_ear: bool, acts: &Acts) {
    let p = palette();
    let blocked = !one_ear && needs_both(m, s);
    let send = |cancels: bool, c: Cmd| {
        if cancels && blocked {
            acts.push(Act::Hint(BOTH.into()));
        } else {
            acts.send(c);
        }
    };
    section(ui, Icon::Anc, "Noise control", "");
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
            send(matches!(modes[i].0, NoiseMode::Anc | NoiseMode::Wind), Cmd::Noise(modes[i].0));
        }
    }
    let levels = |have: &[u8], all: &[(u8, &'static str, &'static str); 3]| -> Vec<_> {
        all.iter().filter(|l| have.contains(&l.0)).copied().collect()
    };
    let anc = shown == Some(NoiseMode::Anc);
    let (list, value, title) = match shown {
        Some(NoiseMode::Anc) => (levels(&spec.anc, &ANC), s.anc_level, "Strength"),
        Some(NoiseMode::Trans) => (levels(&spec.trans, &TRANS), s.trans_level, "Transparency level"),
        _ => (Vec::new(), None, ""),
    };
    if !list.is_empty() {
        ui.add_space(8.0);
        let sel = list.iter().position(|l| Some(l.0) == value);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.label(medium_text(title, 12.6, p.on_surface));
            if let Some(i) = sel {
                ui.label(body_text(list[i].2, 11.6, p.on_surface_variant));
            }
        });
        ui.add_space(4.0);
        let names: Vec<&str> = list.iter().map(|l| l.1).collect();
        if let Some(i) = choices(ui, ("level", title), &names, sel, list.len()) {
            send(anc, if anc { Cmd::AncLevel(list[i].0) } else { Cmd::TransLevel(list[i].0) });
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
            if on && mode == NoiseMode::Extreme && !blocked {
                acts.ask(
                    title,
                    "Your device switches to its strongest noise reduction. The battery drains faster while it is on.".into(),
                    "Turn on",
                    Cmd::Noise(mode),
                );
            } else {
                send(on, if on { Cmd::Noise(mode) } else { off });
            }
        }
    }
}

struct Switch {
    icon: Icon,
    title: &'static str,
    sub: &'static str,
    value: Option<bool>,
    cmd: fn(bool) -> Cmd,
    /// Only changes while both earphones are out of the case.
    both: bool,
    /// Asked before the change, when it interrupts the sound.
    warn: Option<&'static str>,
}

fn switches(m: &Model, s: &State) -> Vec<Switch> {
    let coupled = m.codecs.contains(&Codec::Multi) || m.proto != Proto::V2;
    let sw = |icon, title, sub, value, cmd| Switch { icon, title, sub, value, cmd, both: false, warn: None };
    let all = [
        (m.game, sw(Icon::Game, "Game mode", "Less delay between picture and sound", s.game, Cmd::Game)),
        (m.dual, Switch {
            both: true,
            warn: coupled.then_some(
                "The device restarts to change this. It reconnects on its own after a few seconds.",
            ),
            ..sw(Icon::Dual, "Dual device", "Connects to two devices at once", s.dual, Cmd::Dual)
        }),
        (m.in_ear, sw(Icon::Ear, "In-ear detection", "Pauses when you take one out", s.in_ear, Cmd::InEar)),
        (
            m.spatial_switch,
            sw(Icon::Spatial, "Spatial audio", "Makes the sound feel wider", s.spatial_switch, Cmd::SpatialSwitch),
        ),
        (m.head_control, sw(Icon::Nod, "Head control", "Answers calls with a nod", s.head_control, Cmd::HeadControl)),
        (
            m.hide_search,
            sw(Icon::Hidden, "Hide from search", "Not visible while connected", s.hide_search, Cmd::HideSearch),
        ),
    ];
    all.into_iter()
        .filter(|(have, sw)| *have && (!m.generic || sw.value.is_some()))
        .map(|x| x.1)
        .collect()
}

fn switch(ui: &mut Ui, w: f32, r: &Switch, m: &Model, s: &State, acts: &Acts) {
    if let Some(v) = switch_tile(ui, vec2(w, 70.0), r.icon, r.title, r.sub, r.value) {
        match r.warn {
            _ if r.both && needs_both(m, s) => acts.push(Act::Hint(BOTH.into())),
            Some(w) => acts.ask(r.title, w.into(), "Continue", (r.cmd)(v)),
            None => acts.send((r.cmd)(v)),
        }
    }
}
