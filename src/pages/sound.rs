//! Equalizer, codec and listening options.

use eframe::egui::{self, vec2, Ui};

use super::device::{needs_both, BOTH};
use crate::app::{Act, Acts, Dialog, Draft};
use crate::config::{Config, EqPreset};
use crate::model::Model;
use crate::proto::*;
use crate::state::State;
use crate::ui::icons::Icon;
use crate::ui::kit::*;
use crate::ui::*;

/// Name and what the limit sounds like.
const HEARING: [(&str, &str); 7] = [
    ("Off", "No limit"),
    ("75 dB", "About as loud as a busy street"),
    ("80 dB", "About as loud as an alarm clock"),
    ("85 dB", "About as loud as city traffic"),
    ("90 dB", "About as loud as a hair dryer"),
    ("95 dB", "About as loud as a passing motorcycle"),
    ("100 dB", "About as loud as an ambulance siren"),
];

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Bass,
    Gain,
    Codec,
    Spatial,
    Loudness,
    EarAdapt,
}

pub fn show(
    ui: &mut Ui,
    m: &Model,
    s: &State,
    draft: &mut Draft,
    cfg: &mut Config,
    acts: &Acts,
) {
    let seen = |reported: bool| !m.generic || reported;
    let mut any = false;
    if m.eq.is_some() && seen(s.eq.is_some()) {
        card(ui, |ui| eq_card(ui, m, s, draft, cfg, acts));
        any = true;
    }
    let parts: Vec<Part> = [
        (Part::Codec, !m.codecs.is_empty() && seen(s.codec.is_some())),
        (Part::Gain, m.gain.is_some_and(|v| s.at_least(v)) && seen(s.gain.is_some())),
        (Part::Bass, m.bass.is_some() && seen(s.bass.is_some())),
        (Part::Spatial, m.spatial && seen(s.spatial.is_some())),
        (Part::Loudness, m.dynamic_eq && seen(s.dynamic_eq.is_some())),
        (Part::EarAdapt, m.ear_adaptive && seen(s.ear_adaptive.is_some())),
    ]
    .into_iter()
    .filter(|x| x.1)
    .map(|x| x.0)
    .collect();
    any |= !parts.is_empty();
    for (i, two) in parts.chunks(2).enumerate() {
        match two {
            [a, b] => pair(ui, ("part", i), |ui| part(ui, *a, m, s, acts), |ui| part(ui, *b, m, s, acts)),
            [a] => card(ui, |ui| part(ui, *a, m, s, acts)),
            _ => {}
        }
    }
    if m.hearing.is_some_and(|v| s.at_least(v)) && seen(s.hearing.is_some()) {
        any = true;
        card(ui, |ui| {
            section(ui, Icon::Shield, "Hearing protection", "Keeps the volume below a level you choose");
            let names = HEARING.map(|h| h.0);
            let sel = s.hearing.map(|v| v as usize);
            if let Some(i) = choices(ui, "hearing", &names, sel, 7) {
                acts.send(Cmd::Hearing(i as u8));
            }
            if let Some(h) = sel.and_then(|i| HEARING.get(i)) {
                note(ui, h.1);
            }
        });
    }
    if !any {
        card(ui, |ui| {
            section(ui, Icon::Sound, "Nothing to set here", "This model has no sound settings");
        });
    }
}

fn on_custom(current: Option<u8>) -> bool {
    current == Some(eq::CUSTOM)
}

fn note(ui: &mut Ui, text: &str) {
    let p = palette();
    ui.add_space(2.0);
    ui.vertical_centered(|ui| {
        ui.label(body_text(text, 11.6, p.on_surface_variant));
    });
}

fn part(ui: &mut Ui, which: Part, m: &Model, s: &State, acts: &Acts) {
    match which {
        Part::Bass => {
            let n = m.bass.unwrap_or(1);
            section(ui, Icon::Sound, "Bass boost", "Fuller bass at low volume");
            let mut names: Vec<String> = (1..=n).map(|i| i.to_string()).collect();
            if n == 2 {
                names = vec!["Standard".into(), "Boost".into()];
            } else if n == 3 {
                names = vec!["Low".into(), "Medium".into(), "High".into()];
            }
            let sel = if s.eq.is_none_or(|e| e == eq::BASS) { s.bass.map(|v| v as usize) } else { None };
            if let Some(i) = choices(ui, "bass", &names, sel, names.len()) {
                acts.send(Cmd::Bass(i as u8));
            }
        }
        Part::Gain => {
            section(ui, Icon::Volume, "Gain", "Base volume of the device");
            let sel = s.gain.map(|v| v as usize);
            if let Some(i) = choices(ui, "gain", &["Low", "Medium", "High"], sel, 3) {
                acts.send(Cmd::Gain(i as u8));
            }
        }
        Part::Codec => {
            section(ui, Icon::Codec, "Audio codec", "The sound may pause while it changes");
            let names: Vec<&str> = m.codecs.iter().map(|c| c.label()).collect();
            let sel = m.codecs.iter().position(|c| Some(*c) == s.codec);
            let cols = match names.len() {
                5.. => 3,
                4 => 2,
                n => n,
            };
            if let Some(i) = choices(ui, "codec", &names, sel, cols) {
                if needs_both(m, s) {
                    acts.push(Act::Hint(BOTH.into()));
                } else if Some(m.codecs[i]) != s.codec {
                    acts.send(Cmd::Codec(m.codecs[i]));
                }
            }
        }
        Part::Spatial => {
            section(ui, Icon::Spatial, "Spatial audio", "Places the sound around you");
            let sel = s.spatial.map(|v| v as usize);
            if let Some(i) = choices(ui, "spatial", &["Off", "Head tracking", "Fixed"], sel, 3) {
                acts.send(Cmd::Spatial(i as u8));
                // Both spatial modes need ear adaptation, as in the vendor's app.
                if i > 0 && m.ear_adaptive && s.ear_adaptive == Some(false) {
                    acts.send(Cmd::EarAdaptive(true));
                }
            }
            if s.spatial.is_some_and(|v| v > 0) {
                ui.add_space(8.0);
                let sel = s.scene.map(|v| v as usize);
                if let Some(i) = choices(ui, "scene", &["TV", "Music", "Movie", "Game"], sel, 4) {
                    acts.send(Cmd::SpatialScene(i as u8));
                }
            }
        }
        Part::Loudness => {
            if let Some(v) = section_switch(
                ui,
                Icon::Volume,
                "Loudness compensation",
                "Keeps bass and treble balanced at every volume",
                s.dynamic_eq,
            ) {
                acts.send(Cmd::DynamicEq(v));
            }
        }
        Part::EarAdapt => {
            if let Some(v) = section_switch(
                ui,
                Icon::Ear,
                "Ear adaptation",
                "Assigns the left and right channel automatically",
                s.ear_adaptive,
            ) {
                if needs_both(m, s) {
                    acts.push(Act::Hint(BOTH.into()));
                } else {
                    acts.send(Cmd::EarAdaptive(v));
                }
            }
        }
    }
}

fn eq_card(
    ui: &mut Ui,
    m: &Model,
    s: &State,
    draft: &mut Draft,
    cfg: &mut Config,
    acts: &Acts,
) {
    let spec = m.eq.as_ref().unwrap();
    let custom = spec.custom && s.at_least(spec.since);
    section(ui, Icon::Sound, "Equalizer", "");
    let mut slots: Vec<(String, u8)> = spec
        .presets
        .iter()
        .chain(&spec.game)
        .filter(|x| s.at_least(x.since))
        .map(|x| (x.label.clone(), x.idx))
        .collect();
    if custom {
        slots.push(("Custom".into(), eq::CUSTOM));
    }
    let names: Vec<&str> = slots.iter().map(|x| x.0.as_str()).collect();
    let current = if draft.eq.is_some() { Some(eq::CUSTOM) } else { s.eq };
    let bands = draft.eq.or(s.custom_eq).unwrap_or_default();
    if !slots.is_empty() {
        let sel = slots.iter().position(|x| Some(x.1) == current);
        let cols = if slots.len() > 5 { slots.len().div_ceil(2) } else { slots.len() };
        if let Some(i) = choices(ui, "eq", &names, sel, cols) {
            match slots[i].1 {
                eq::CUSTOM if on_custom(current) => {}
                eq::CUSTOM => acts.push(Act::SendEq(bands)),
                idx => {
                    draft.eq = None;
                    acts.send(Cmd::Eq(idx));
                }
            }
        }
    }
    let on = custom && on_custom(current);
    if on {
        ui.add_space(10.0);
        if let Some(b) = equalizer(ui, &bands, &EQ_BANDS, EQ_LIMIT) {
            acts.push(Act::SendEq(b));
        }
        note(ui, "Drag the points to shape the sound");
    } else if let Some(x) = spec.presets.iter().chain(&spec.game).find(|x| Some(x.idx) == current) {
        if x.curve.is_empty() {
            note(ui, "No measured curve is available for this mode");
        } else {
            ui.add_space(10.0);
            let base = spec.presets.iter().find(|p| p.label == "HIFI" && p.idx != x.idx);
            response(ui, &x.label, &x.curve, base.map(|b| (b.label.as_str(), b.curve.as_slice())));
            note(ui, "Measured sound of this mode. The rise near 3 kHz is normal for earphones.");
        }
    }
    if !custom {
        if spec.custom && s.firmware.is_some() {
            note(ui, "A custom equalizer needs newer firmware");
        }
        return;
    }
    if !on && cfg.eq_presets.is_empty() {
        return;
    }
    ui.add_space(8.0);
    separator(ui);
    ui.add_space(8.0);
    my_presets(ui, &bands, on, draft, cfg, acts);
}

/// Saved curves, and the name, reset, delete and save controls of the current one.
fn my_presets(ui: &mut Ui, bands: &[i8; 10], on: bool, draft: &mut Draft, cfg: &mut Config, acts: &Acts) {
    let p = palette();
    draft.eq_edit = draft.eq_edit.filter(|i| *i < cfg.eq_presets.len());
    ui.label(medium_text("Your presets", 12.6, p.on_surface));
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        for (i, x) in cfg.eq_presets.iter().enumerate() {
            if chip(ui, ("mine", i), &x.name, on && draft.eq_edit == Some(i)) {
                draft.eq_edit = Some(i);
                draft.eq_name = x.name.clone();
                acts.push(Act::SendEq(x.bands));
            }
        }
        if on && chip(ui, "new", "+  New", draft.eq_edit.is_none()) {
            draft.eq_edit = None;
            draft.eq_name.clear();
        }
    });
    // Editing belongs to the custom curve.
    if !on {
        return;
    }
    ui.add_space(6.0);
    let name = draft.eq_name.trim().to_owned();
    let old = draft.eq_edit.map(|i| cfg.eq_presets[i].clone());
    let changed = old.as_ref().is_none_or(|o| o.name != name || o.bands != *bands);
    let ready = !name.is_empty() && changed;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let edit = ui.add(text_field(&mut draft.eq_name, "Name this curve", 190.0));
        let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let save = ui.add(m3_filled_button("Save", vec2(80.0, 34.0), ready)).clicked();
        if ready && (save || enter) {
            let taken = cfg
                .eq_presets
                .iter()
                .enumerate()
                .any(|(i, x)| Some(i) != draft.eq_edit && x.name.eq_ignore_ascii_case(&name));
            if taken {
                acts.push(Act::Hint(format!("You already have a preset called {name}")));
            } else {
                let new = EqPreset { name: name.clone(), bands: *bands };
                match draft.eq_edit {
                    Some(i) => cfg.eq_presets[i] = new,
                    None => {
                        cfg.eq_presets.push(new);
                        draft.eq_edit = Some(cfg.eq_presets.len() - 1);
                    }
                }
                acts.push(Act::SaveConfig);
                acts.push(Act::Toast(format!("Saved {name}")));
            }
        }
        // Back to a flat curve, as in the vendor's app.
        let curved = *bands != [0; 10];
        if ui.add(m3_tonal_button("Reset", vec2(80.0, 34.0), curved)).clicked() {
            acts.push(Act::SendEq([0; 10]));
        }
        if let (Some(i), Some(old)) = (draft.eq_edit, old) {
            if ui.add(m3_tonal_button("Delete", vec2(80.0, 34.0), true)).clicked() {
                acts.push(Act::Ask(Dialog {
                    title: format!("Delete {}?", old.name),
                    body: "This preset is removed from the app. It can't be undone.".into(),
                    confirm: "Delete",
                    danger: true,
                    act: vec![Act::DeletePreset(i)],
                }));
            }
        }
    });
}

/// Selectable pill as wide as its text.
fn chip(ui: &mut Ui, key: impl std::hash::Hash, text: &str, on: bool) -> bool {
    use eframe::egui::{Color32, Rounding, Sense, Stroke};
    let p = palette();
    let fg = if on { p.on_primary_container } else { p.on_surface };
    let g = ui.painter().layout_no_wrap(text.to_owned(), font_medium(12.2), fg);
    let (r, _) = ui.allocate_exact_size(vec2(g.size().x + 28.0, 32.0), Sense::hover());
    let resp = ui.interact(r, ui.id().with(key), Sense::click());
    hand_on_hover(&resp);
    let fill = match (on, resp.hovered()) {
        (true, _) => p.primary_container,
        (_, true) => p.surface_container_highest,
        _ => p.surface_container_high,
    };
    let line = if on { p.primary } else { Color32::TRANSPARENT };
    ui.painter().rect(r, Rounding::same(16.0), fill, Stroke::new(1.2_f32, line));
    ui.painter().galley(r.center() - g.size() * 0.5, g, fg);
    resp.clicked()
}
