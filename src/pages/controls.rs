//! Touch actions, prompts, find device, speaker group and recording mode.

use std::time::{Duration, Instant};

use eframe::egui::{vec2, Align, Layout, Ui};

use crate::app::{Act, Acts, Dialog, Draft};
use crate::link::mac_text;
use crate::model::{KeySpec, Kind, Model, Proto};
use crate::proto::*;
use crate::state::{key_value, GroupState, State};
use crate::ui::icons::Icon;
use crate::ui::kit::*;
use crate::ui::*;

const PRESS: [&str; 4] = ["Single press", "Double press", "Triple press", "Long press"];
const TAP: [&str; 4] = ["Tap", "Double tap", "Triple tap", "Long tap"];

pub fn show(ui: &mut Ui, m: &Model, s: &State, draft: &mut Draft, acts: &Acts) {
    let seen = |reported: bool| !m.generic || reported;
    if let Some(t) = &m.touch {
        if seen(!s.touch_keys.is_empty()) {
            card(ui, |ui| {
                keys(
                    ui,
                    ("Touch controls", "Choose what each touch or button press does"),
                    t,
                    &s.touch_keys,
                    t.switch.then_some(s.touch),
                    &PRESS,
                    acts,
                    Cmd::TouchSwitch,
                    |side, key, value| Cmd::TouchKey { side, key, value },
                )
            });
        }
    }
    if let Some(t) = &m.tap {
        if seen(!s.tap_keys.is_empty()) {
            card(ui, |ui| {
                keys(
                    ui,
                    ("Tap gestures", "Tap near your ear to control playback"),
                    t,
                    &s.tap_keys,
                    Some(s.tap),
                    &TAP,
                    acts,
                    Cmd::TapSwitch,
                    |side, key, value| Cmd::TapKey { side, key, value },
                )
            });
        }
    }
    let cycle = m.anc_cycle && seen(s.cycle.is_some());
    let prompts = (m.ding.is_some() && seen(s.ding.is_some()))
        || (m.language && seen(s.english.is_some()));
    match (cycle, prompts) {
        (true, true) => pair(
            ui,
            "cycle",
            |ui| anc_cycle(ui, m, s, acts),
            |ui| prompt(ui, m, s, acts),
        ),
        (true, false) => card(ui, |ui| anc_cycle(ui, m, s, acts)),
        (false, true) => card(ui, |ui| prompt(ui, m, s, acts)),
        _ => {}
    }
    if m.find {
        card(ui, |ui| find(ui, m, s, acts));
    }
    if m.fit_test {
        card(ui, |ui| fit(ui, s, draft, acts));
    }
    if m.pro_mic {
        card(ui, |ui| pro_mic(ui, s, acts));
    }
    if m.group {
        card(ui, |ui| group(ui, &s.group, acts));
    }
}

#[allow(clippy::too_many_arguments)]
fn keys(
    ui: &mut Ui,
    title: (&str, &str),
    spec: &KeySpec,
    values: &[(u8, u8, u8)],
    switch: Option<Option<bool>>,
    names: &[&str; 4],
    acts: &Acts,
    set: fn(bool) -> Cmd,
    key: fn(u8, u8, u8) -> Cmd,
) {
    let p = palette();
    let mut on = true;
    match switch {
        Some(v) => {
            on = v.unwrap_or(true);
            if let Some(v) = section_switch(ui, Icon::Controls, title.0, title.1, v) {
                acts.send(set(v));
            }
            separator(ui);
            ui.add_space(6.0);
        }
        None => section(ui, Icon::Controls, title.0, title.1),
    }
    let actions: Vec<&str> = spec.actions.iter().map(|a| a.label.as_str()).collect();
    ui.add_enabled_ui(on, |ui| {
        for (ri, sides) in spec.sides.chunks(2).enumerate() {
            if ri > 0 {
                ui.add_space(10.0);
            }
            let n = if spec.sides.len() == 1 { 1 } else { 2 };
            let gap = 28.0;
            let w = ((ui.available_width() - gap * (n as f32 - 1.0)) / n as f32).floor();
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for side in sides {
                    ui.allocate_ui_with_layout(vec2(w, 0.0), Layout::top_down(Align::Min), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        ui.set_width(w);
                        let label = match (&side.label, side.side, n) {
                            (Some(l), ..) => l.as_str(),
                            (None, _, 1) => "",
                            (None, 0, _) => "Left",
                            _ => "Right",
                        };
                        if !label.is_empty() {
                            ui.label(display_text(label, 12.8, p.primary));
                            ui.add_space(2.0);
                        }
                        for k in &side.keys {
                            let name = names[(*k as usize - 1).min(3)];
                            let dw = (w * 0.58).min(230.0);
                            row(ui, name, "", dw, |ui| {
                                if let (4, Some(l)) = (k, &spec.long_action) {
                                    ui.label(medium_text(l, 12.2, p.on_surface_variant));
                                    return;
                                }
                                let v = key_value(values, side.side, *k);
                                let sel = spec.actions.iter().position(|a| Some(a.v) == v);
                                let id = ("key", side.side, *k, title.0.len());
                                if let Some(i) = dropdown(ui, id, &actions, sel, "–", dw) {
                                    acts.send(key(side.side, *k, spec.actions[i].v));
                                }
                            });
                        }
                    });
                }
            });
        }
    });
}

fn anc_cycle(ui: &mut Ui, m: &Model, s: &State, acts: &Acts) {
    section(ui, Icon::Anc, "Noise control by touch", "The modes a press steps through");
    let has = |x: &str| m.noise.as_ref().is_none_or(|n| n.modes.iter().any(|y| y == x));
    let now = s.cycle.unwrap_or_default();
    let all: [(&str, &str, bool, fn(&mut Cycle, bool)); 4] = [
        ("anc", "Noise cancelling", now.anc, |c, v| c.anc = v),
        ("wind", "Wind reduction", now.wind, |c, v| c.wind = v),
        ("trans", "Transparency", now.trans, |c, v| c.trans = v),
        ("normal", "Off", now.normal, |c, v| c.normal = v),
    ];
    for (id, name, v, set) in all {
        if !has(id) {
            continue;
        }
        if let Some(on) = toggle(ui, name, "", s.cycle.map(|_| v)) {
            let mut next = now;
            set(&mut next, on);
            // Modes this model does not have don't count.
            let left = [("anc", next.anc), ("wind", next.wind), ("trans", next.trans), ("normal", next.normal)]
                .iter()
                .filter(|(id, on)| *on && has(id))
                .count();
            if left >= 2 {
                acts.send(Cmd::AncCycle(next));
            } else {
                acts.push(Act::Hint("At least two modes must stay on".into()));
            }
        }
    }
}

fn prompt(ui: &mut Ui, m: &Model, s: &State, acts: &Acts) {
    let p = palette();
    section(ui, Icon::Voice, "Voice and sounds", "Prompts the device plays");
    if let Some(d) = &m.ding {
        ui.label(medium_text("Prompt volume", 12.6, p.on_surface));
        ui.add_space(4.0);
        let off = d.off && s.at_least(d.since);
        let mut names = vec!["1", "2", "3", "4", "5"];
        if off {
            names.insert(0, "Off");
        }
        let base = u8::from(!off);
        let sel = s.ding.and_then(|v| v.checked_sub(base)).map(|v| v as usize);
        if let Some(i) = choices(ui, "ding", &names, sel, names.len()) {
            acts.send(Cmd::Ding(i as u8 + base));
        }
    }
    if m.language && (!m.generic || s.english.is_some()) {
        ui.add_space(10.0);
        ui.label(medium_text("Voice prompt language", 12.6, p.on_surface));
        ui.add_space(4.0);
        let sel = s.english.map(|e| usize::from(!e));
        if let Some(i) = choices(ui, "language", &["English", "Chinese"], sel, 2) {
            acts.send(Cmd::English(i == 0));
        }
    }
}

fn find(ui: &mut Ui, m: &Model, s: &State, acts: &Acts) {
    let sides = m.kind == Kind::Tws;
    // The older earphone protocol has no command for both sides at once.
    let both = !matches!(m.proto, Proto::Zt229 | Proto::Zt219);
    section(
        ui,
        Icon::Find,
        "Find my device",
        "Plays a loud sound. Take the device off your ears first.",
    );
    let (names, targets): (Vec<&str>, Vec<FindTarget>) = if sides {
        let mut n = vec!["Left", "Right"];
        let mut t = vec![FindTarget::Left, FindTarget::Right];
        if both {
            n.insert(1, "Both");
            t.insert(1, FindTarget::Both);
        }
        (n, t)
    } else {
        (vec!["Play sound"], vec![FindTarget::Both])
    };
    let active = s.find.filter(|f| *f != FindTarget::Off);
    let mut names = names;
    names.push("Stop");
    let sel = active.and_then(|f| targets.iter().position(|t| *t == f));
    if let Some(i) = choices(ui, "find", &names, sel, names.len()) {
        match targets.get(i) {
            Some(t) if active == Some(*t) => acts.send(Cmd::Find(FindTarget::Off)),
            Some(t) => acts.push(Act::Ask(Dialog {
                title: "Play a loud sound?".into(),
                body: "Make sure nobody is wearing the device. The sound can hurt your ears.".into(),
                confirm: "Play",
                danger: false,
                act: vec![Act::Send(Cmd::Find(*t))],
            })),
            None => acts.send(Cmd::Find(FindTarget::Off)),
        }
    }
}

fn fit(ui: &mut Ui, s: &State, draft: &mut Draft, acts: &Acts) {
    let busy = draft.testing.is_some_and(|t| t.elapsed() < Duration::from_secs(20));
    let sub = match (busy, s.fit) {
        (true, _) => "Testing. Keep both earphones in and stay quiet.",
        (_, Some(true)) => "Your ear tips fit well",
        (_, Some(false)) => "Adjust the earphones or try another tip size",
        _ => "Checks how well your ear tips seal. Wear both earphones and stay quiet.",
    };
    row(ui, "Ear tip fit test", sub, 120.0, |ui| {
        if ui.add(m3_filled_button("Start test", vec2(110.0, 34.0), !busy)).clicked() && !busy {
            draft.testing = Some(Instant::now());
            acts.send(Cmd::FitTest);
        }
    });
}

fn pro_mic(ui: &mut Ui, s: &State, acts: &Acts) {
    section(
        ui,
        Icon::Device(Kind::Mic),
        "Professional recording",
        "High-quality microphone sound through the 2.4 GHz receiver",
    );
    if let Some(v) = toggle(
        ui,
        "Allow recording mode",
        "Then start it here or with four presses on the headset",
        s.pro_mic_active,
    ) {
        acts.send(Cmd::ProMicActivate(v));
    }
    separator(ui);
    let ready = s.pro_mic_active == Some(true);
    ui.add_enabled_ui(ready, |ui| {
        if let Some(v) =
            toggle(ui, "Recording mode", "Calls and playback stop while it is on", s.pro_mic)
        {
            if v {
                acts.ask(
                    "Turn on recording mode?",
                    "The headset can't take calls or play sound while recording mode is on.".into(),
                    "Turn on",
                    Cmd::ProMic(true),
                );
            } else {
                acts.send(Cmd::ProMic(false));
            }
        }
    });
}

fn speaker_state(code: u8) -> &'static str {
    match code {
        0 => "Connecting",
        1 => "In the group",
        0x0A => "Offline",
        0x0B => "Used by another speaker",
        0x0C => "Group is full",
        0x0D => "Can't be grouped",
        0x0E => "Needs newer firmware",
        0x0F => "No answer",
        0x10 => "Battery too low",
        0x11 => "Audio link failed",
        _ => "Could not join",
    }
}

fn mac(m: &[u8; 6]) -> String {
    mac_text(m.iter().fold(0, |a, b| (a << 8) | *b as u64))
}

fn group(ui: &mut Ui, g: &GroupState, acts: &Acts) {
    let p = palette();
    if let Some(v) = section_switch(
        ui,
        Icon::Device(Kind::Speaker),
        "Speaker group",
        "Play the same sound on several speakers",
        g.on,
    ) {
        acts.push(Act::Ask(Dialog {
            title: if v { "Turn on group mode?" } else { "Turn off group mode?" }.into(),
            body: "The speaker restarts and switches to AAC / SBC. It reconnects on its own.".into(),
            confirm: "Continue",
            danger: false,
            act: vec![Act::Send(Cmd::Group { on: v, stereo: g.stereo })],
        }));
    }
    if g.on != Some(true) {
        return;
    }
    if g.master == Some(false) {
        ui.label(body_text(
            "This speaker follows another one. Change the group on the main speaker.",
            12.0,
            p.on_surface_variant,
        ));
        return;
    }
    separator(ui);
    if let Some(v) = toggle(
        ui,
        "Stereo pair",
        "Two speakers, one for each channel",
        Some(g.stereo),
    ) {
        if v && g.speakers.len() > 1 {
            acts.push(Act::Hint("Remove speakers until one is left first".into()));
        } else {
            acts.send(Cmd::Group { on: true, stereo: v });
        }
    }
    separator(ui);
    ui.add_space(6.0);
    let members = || -> Vec<Member> {
        g.speakers.iter().map(|s| Member { channel: s.channel, mac: s.mac }).collect()
    };
    let max = if g.stereo { 1 } else { g.max.max(1) as usize };
    ui.label(medium_text(
        &format!("In this group ({} of {max})", g.speakers.len()),
        12.6,
        p.on_surface,
    ));
    if g.speakers.is_empty() {
        ui.label(body_text("No other speaker yet", 11.8, p.on_surface_variant));
    }
    for (i, sp) in g.speakers.iter().enumerate() {
        let title = format!("Speaker {}", mac(&sp.mac));
        row(ui, &title, speaker_state(sp.state), 280.0, |ui| {
            if ui.add(m3_tonal_button("Remove", vec2(84.0, 32.0), true)).clicked() {
                let mut m = members();
                m.remove(i);
                acts.ask(
                    "Remove this speaker?",
                    "It stops playing together with this one.".into(),
                    "Remove",
                    Cmd::GroupMembers(m),
                );
            }
            let names = ["Both channels", "Left", "Right"];
            if let Some(c) =
                dropdown(ui, ("ch", i), &names, Some(sp.channel as usize), "–", 160.0)
            {
                let mut m = members();
                m[i].channel = c as u8;
                acts.send(Cmd::GroupMembers(m));
            }
        });
    }
    ui.add_space(6.0);
    separator(ui);
    row(ui, "Nearby speakers", "Turn on group mode on the other speaker too", 120.0, |ui| {
        if ui.add(m3_tonal_button("Search", vec2(100.0, 32.0), true)).clicked() {
            acts.send(Cmd::GroupScan);
        }
    });
    for (addr, rssi) in &g.found {
        if g.speakers.iter().any(|s| s.mac == *addr) {
            continue;
        }
        let sub = format!("Signal {rssi} dBm");
        row(ui, &format!("Speaker {}", mac(addr)), &sub, 100.0, |ui| {
            let room = g.speakers.len() < max;
            if ui.add(m3_filled_button("Add", vec2(84.0, 32.0), room)).clicked() && room {
                let mut m = members();
                m.push(Member { channel: if g.stereo { 2 } else { 0 }, mac: *addr });
                acts.send(Cmd::GroupMembers(m));
            }
        });
    }
}
