//! Draws every page of every model without a window.

use eframe::egui::{self, pos2, vec2, Rect};

use crate::app::{Act, Acts, Draft};
use crate::config::Config;
use crate::link::sample_reports;
use crate::model::{models, Model};
use crate::pages;
use crate::state::State;

fn texts(shapes: &[egui::epaint::ClippedShape]) -> Vec<(String, Rect)> {
    fn walk(s: &egui::Shape, out: &mut Vec<(String, Rect)>) {
        match s {
            egui::Shape::Text(t) => out.push((t.galley.text().to_owned(), t.visual_bounding_rect())),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    shapes.iter().for_each(|s| walk(&s.shape, &mut out));
    out
}

fn draw(ctx: &egui::Context, m: &'static Model, s: &State, page: u8, width: f32, events: Vec<egui::Event>) -> (Vec<Act>, Vec<(String, Rect)>) {
    let acts = Acts::default();
    let mut draft = Draft::default();
    let mut cfg = Config::default();
    cfg.eq_presets.push(crate::config::EqPreset { name: "Mine".into(), bands: [1; 10] });
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(width, 2400.0))),
        events,
        ..Default::default()
    };
    let out = ctx.run(input, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| match page {
            0 if m.mic => pages::mic::overview(ui, &s.mic, &acts),
            0 => pages::device::settings(ui, m, s, false, &acts),
            1 if m.mic => pages::mic::sound(ui, &s.mic, &acts),
            2 if m.mic => pages::mic::controls(ui, &s.mic, &mut draft, &acts),
            1 => pages::sound::show(ui, m, s, &mut draft, &mut cfg, &acts),
            _ => pages::controls::show(ui, m, s, &mut draft, &acts),
        });
    });
    (acts.take(), texts(&out.shapes))
}

fn context() -> egui::Context {
    let ctx = egui::Context::default();
    crate::ui::install_fonts(&ctx);
    crate::ui::sync_theme(&ctx, crate::config::ThemeMode::Dark);
    ctx
}

#[test]
fn every_page_of_every_model() {
    for m in models().iter().filter(|m| m.supported()) {
        let mut full = State::default();
        sample_reports(m).iter().for_each(|e| full.apply(e));
        for state in [State::default(), full] {
            for page in 0..3 {
                for width in [628.0, 900.0] {
                    let ctx = context();
                    let mut last = Vec::new();
                    for _ in 0..3 {
                        let (acts, t) = draw(&ctx, m, &state, page, width, vec![]);
                        assert!(acts.is_empty(), "{} page {page} acts by itself", m.id);
                        last = t;
                    }
                    for (t, r) in &last {
                        assert!(!t.contains("widget ID"), "{} page {page}: duplicate id", m.id);
                        assert!(
                            t.is_empty() || (r.left() >= 0.0 && r.right() <= width),
                            "{} page {page} at {width}: \"{t}\" is cut off",
                            m.id
                        );
                    }
                }
            }
        }
    }
}

/// Clicks a label and returns what the page asks for.
fn click(id: &str, page: u8, label: &str) -> Vec<Act> {
    let m = crate::model::by_id(id).unwrap();
    let mut s = State::default();
    sample_reports(m).iter().for_each(|e| s.apply(e));
    let ctx = context();
    draw(&ctx, m, &s, page, 900.0, vec![]);
    let (_, t) = draw(&ctx, m, &s, page, 900.0, vec![]);
    let at = t.iter().rev().find(|x| x.0 == label).unwrap_or_else(|| panic!("no {label}")).1.center();
    let button = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    let mut acts = draw(&ctx, m, &s, page, 900.0, vec![egui::Event::PointerMoved(at), button(true)]).0;
    acts.extend(draw(&ctx, m, &s, page, 900.0, vec![button(false)]).0);
    acts
}

#[test]
fn clicks_send_the_right_command() {
    use crate::model::Codec;
    use crate::proto::*;
    let sent = |id, page, label| match click(id, page, label).as_slice() {
        [Act::Send(c)] => c.clone(),
        other => panic!("{label}: {} actions", other.len()),
    };
    assert_eq!(sent("CERAMICS_MK2", 0, "Transparency"), Cmd::Noise(NoiseMode::Trans));
    assert_eq!(sent("CERAMICS_MK2", 0, "Light"), Cmd::AncLevel(1));
    assert_eq!(sent("CERAMICS_MK2", 1, "HIFI"), Cmd::Eq(eq::HIFI));
    assert_eq!(sent("CERAMICS_MK2", 1, "LDAC"), Cmd::Codec(Codec::Ldac));
    assert_eq!(sent("CERAMICS_MK2", 2, "Off"), Cmd::Ding(0));
    assert_eq!(sent("CERAMICS_MK2", 2, "Chinese"), Cmd::English(false));
    assert_eq!(sent("ASTROX", 2, "5"), Cmd::Ding(5));
    assert_eq!(sent("ASTROX", 1, "85 dB"), Cmd::Hearing(3));
    assert_eq!(sent("AURAMIC", 0, "Mono"), Cmd::Mic(MicCmd::Channel(1)));
    // A loud sound is never played without asking.
    assert!(matches!(click("CERAMICS_MK2", 2, "Both").as_slice(), [Act::Ask(_)]));
}

#[test]
fn measured_curves() {
    let eq = crate::model::by_id("CERAMICS_MK2").unwrap().eq.as_ref().unwrap();
    let at = |label: &str, hz: f32| {
        let c = &eq.presets.iter().find(|x| x.label == label).unwrap().curve;
        assert_eq!(c.len(), 193);
        let k = (hz / 20.3).ln() / (17000.0f32 / 20.3).ln() * 192.0;
        c[k.round() as usize]
    };
    let near = |a: f32, b: f32| assert!((a - b).abs() < 0.5, "{a} is not {b}");
    near(at("HIFI", 1000.0), 0.0);
    near(at("POP", 1000.0) - at("HIFI", 1000.0), -2.4);
    near(at("ROCK", 50.0) - at("HIFI", 50.0), 3.3);
    near(at("ROCK", 12000.0) - at("HIFI", 12000.0), 3.3);
}

#[test]
fn case_battery_explains_itself() {
    let m = crate::model::by_id("CERAMICS_MK2").unwrap();
    let mut s = State { has_case: true, ..Default::default() };
    let tell = |s: &State| {
        let ctx = context();
        let mut text = Vec::new();
        for press in [None, Some(true), Some(false)] {
            let acts = Acts::default();
            let at = pos2(560.0, 40.0);
            let mut events = vec![egui::Event::PointerMoved(at)];
            events.extend(press.map(|pressed| egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            }));
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(700.0, 300.0))),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| pages::device::batteries(ui, m, s, &acts));
            });
            text.extend(acts.take().into_iter().filter_map(|a| match a {
                Act::Tell(_, t) => Some(t),
                _ => None,
            }));
        }
        assert_eq!(text.len(), 1);
        text.remove(0)
    };
    assert!(tell(&s).starts_with("No level known yet"));
    s.case = Some(crate::proto::Cell { percent: Some(60), charging: false });
    s.case_old = true;
    s.case_time = Some("1 Jan 2026, 10:05".into());
    assert!(tell(&s).starts_with("Last known level: 60%\nUpdated: 1 Jan 2026, 10:05"));
    // Nothing to explain while the level is live.
    s.case_old = false;
    assert_eq!(tell(&s), "Level now: 60%\nUpdated: 1 Jan 2026, 10:05");
    s.case = Some(crate::proto::Cell { percent: Some(60), charging: true });
    assert_eq!(tell(&s), "Level now: 60%\nThe case is charging\nUpdated: 1 Jan 2026, 10:05");
}

/// Small random numbers, the same in every run.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u8 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 24) as u8
    }
}

/// Whatever a device sends, nothing may crash: noise, and real frames with wrong values.
#[test]
fn nonsense_from_a_device_is_harmless() {
    use crate::proto::Wire;
    let mut d = Dice(0x5EED_1234_ABCD);
    for m in models().iter().filter(|m| m.supported()) {
        let mut s = State::default();
        let mut wire = Wire::new(m);
        for _ in 0..3000 {
            let mut f: Vec<u8> = (0..d.next() % 40).map(|_| d.next()).collect();
            if d.next() % 4 > 0 {
                // Values of the current protocol with a valid frame around them, after a pause.
                wire.drop_partial();
                let n = d.next() % 14;
                let mut p = vec![0xDD, d.next(), n + 1, if d.next() % 2 > 0 { d.next() % 0x50 } else { d.next() }];
                let small = d.next() % 2 > 0;
                p.extend((0..n).map(|_| if small { d.next() % 12 } else { d.next() }));
                p.push(p.iter().fold(0u8, |a, b| a.wrapping_add(*b)));
                p.push(0xAA);
                f = p;
            }
            for ev in wire.feed(&f) {
                s.apply(&ev);
            }
        }
        // The frames did get through.
        assert!(m.proto != crate::model::Proto::V2 || m.mic || s.hearing.is_some(), "{}", m.id);
        for page in 0..3 {
            let ctx = context();
            for _ in 0..2 {
                draw(&ctx, m, &s, page, 760.0, vec![]);
            }
        }
        pages::device::cells(m, &s);
    }
}
