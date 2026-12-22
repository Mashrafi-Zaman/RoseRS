//! Equalizer, codec and listening options.

use eframe::egui::{self, vec2, Ui};

use crate::app::{Act, Acts, Draft};
use crate::config::{Config, EqPreset};
use crate::model::Model;
use crate::proto::*;
use crate::state::State;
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
            heading(ui, "Hearing protection", "Keeps the volume below a level you choose");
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
            heading(ui, "Nothing to set here", "This model has no sound settings.");
        });
    }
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
            heading(ui, "Bass boost", "Fuller bass at low volume");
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
            heading(ui, "Gain", "Base volume of the device");
            let sel = s.gain.map(|v| v as usize);
            if let Some(i) = choices(ui, "gain", &["Low", "Medium", "High"], sel, 3) {
                acts.send(Cmd::Gain(i as u8));
            }
        }
        Part::Codec => {
            heading(ui, "Audio codec", "The sound may pause while it changes");
            let names: Vec<&str> = m.codecs.iter().map(|c| c.label()).collect();
            let sel = m.codecs.iter().position(|c| Some(*c) == s.codec);
            let cols = match names.len() {
                5.. => 3,
                4 => 2,
                n => n,
            };
            if let Some(i) = choices(ui, "codec", &names, sel, cols) {
                acts.send(Cmd::Codec(m.codecs[i]));
            }
        }
        Part::Spatial => {
            heading(ui, "Spatial audio", "Places the sound around you");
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
            if let Some(v) = toggle(
                ui,
                "Loudness compensation",
                "Keeps bass and treble balanced at every volume",
                s.dynamic_eq,
            ) {
                acts.send(Cmd::DynamicEq(v));
            }
        }
        Part::EarAdapt => {
            if let Some(v) = toggle(
                ui,
                "Ear adaptation",
                "Assigns the left and right channel automatically",
                s.ear_adaptive,
            ) {
                acts.send(Cmd::EarAdaptive(v));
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
    let p = palette();
    let spec = m.eq.as_ref().unwrap();
    let custom = spec.custom && s.at_least(spec.since);
    heading(ui, "Equalizer", "");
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
                eq::CUSTOM => acts.push(Act::SendEq(bands)),
                idx => {
                    draft.eq = None;
                    acts.send(Cmd::Eq(idx));
                }
            }
        }
    }
    if !custom {
        if spec.custom && s.firmware.is_some() {
            note(ui, "A custom equalizer needs newer firmware");
        }
        return;
    }
    ui.add_space(10.0);
    let on = current == Some(eq::CUSTOM);
    if let Some(b) = equalizer(ui, &bands, &EQ_BANDS, EQ_LIMIT, on) {
        acts.push(Act::SendEq(b));
    }
    if !on {
        note(ui, "Drag a point to switch to your own curve");
    }
    ui.add_space(8.0);
    separator(ui);
    ui.add_space(6.0);
    row(ui, "My curves", "", 340.0, |ui| {
            let name = draft.eq_name.trim().to_owned();
            let known = cfg.eq_presets.iter().position(|x| x.name.eq_ignore_ascii_case(&name));
            let ok = !name.is_empty() && on;
            let label = if known.is_some() { "Replace" } else { "Save" };
            if ui.add(m3_filled_button(label, vec2(84.0, 32.0), ok)).clicked() && ok {
                match known {
                    Some(i) => cfg.eq_presets[i].bands = bands,
                    None => cfg.eq_presets.push(EqPreset { name: name.clone(), bands }),
                }
                draft.eq_name.clear();
                acts.push(Act::SaveConfig);
                acts.push(Act::Toast(format!("Saved {name}")));
            }
            let edit = egui::TextEdit::singleline(&mut draft.eq_name)
                .hint_text("Name this curve")
                .char_limit(24)
                .font(font_regular(12.4))
                .margin(egui::Margin::symmetric(12.0, 7.0))
                .desired_width(150.0);
            ui.add_enabled(on, edit);
            if ui.add(m3_tonal_button("Flat", vec2(70.0, 32.0), true)).clicked() {
                acts.push(Act::SendEq([0; 10]));
            }
    });
    if cfg.eq_presets.is_empty() {
        ui.label(body_text("Curves you save appear here.", 11.8, p.on_surface_variant));
        return;
    }
    ui.add_space(4.0);
    let mut remove = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        for (i, x) in cfg.eq_presets.iter().enumerate() {
            let sel = on && x.bands == bands;
            let resp = ui
                .push_id(("mine", i), |ui| chip(ui, &x.name, sel))
                .inner;
            if resp.0 {
                acts.push(Act::SendEq(x.bands));
            }
            if resp.1 {
                remove = Some(i);
            }
        }
    });
    if let Some(i) = remove {
        cfg.eq_presets.remove(i);
        acts.push(Act::SaveConfig);
    }
}

/// Pill with a remove button: (picked, removed).
fn chip(ui: &mut Ui, text: &str, on: bool) -> (bool, bool) {
    use eframe::egui::{pos2, Align2, Rect, Rounding, Sense, Stroke};
    let p = palette();
    let g = ui.painter().layout_no_wrap(text.to_owned(), font_medium(12.2), p.on_surface);
    let (r, _) = ui.allocate_exact_size(vec2(g.size().x + 46.0, 32.0), Sense::hover());
    let x = Rect::from_min_max(pos2(r.right() - 30.0, r.top()), r.max);
    let pick = ui.interact(r.with_max_x(x.left()), ui.id().with("pick"), Sense::click());
    let del = ui.interact(x, ui.id().with("del"), Sense::click()).on_hover_text("Delete");
    hand_on_hover(&pick);
    hand_on_hover(&del);
    let fill = if on { p.primary_container } else { p.surface_container_high };
    let line = if on { p.primary } else { eframe::egui::Color32::TRANSPARENT };
    ui.painter().rect(r, Rounding::same(16.0), fill, Stroke::new(1.2_f32, line));
    let fg = if on { p.on_primary_container } else { p.on_surface };
    ui.painter().text(
        pos2(r.left() + 14.0, r.center().y),
        Align2::LEFT_CENTER,
        text,
        font_medium(12.2),
        fg,
    );
    let c = pos2(x.center().x - 3.0, x.center().y);
    let col = if del.hovered() { p.danger } else { p.on_surface_variant };
    for d in [vec2(3.5, 3.5), vec2(3.5, -3.5)] {
        ui.painter().line_segment([c - d, c + d], Stroke::new(1.6_f32, col));
    }
    (pick.clicked(), del.clicked())
}
