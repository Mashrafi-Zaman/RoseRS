//! A pretend device for development builds and tests.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::time::Duration;

use super::{Msg, Out, Via};
use crate::model::{Codec, Model, Slot};
use crate::proto::*;
use crate::state::State;

pub(super) fn run(model: &'static Model, rx: Receiver<Cmd>, out: &Out, stop: &AtomicBool) -> String {
    out.send(Msg::Open(Via::Spp));
    std::thread::sleep(Duration::from_millis(80));
    for ev in initial(model) {
        out.send(Msg::Event(ev));
    }
    while let Ok(cmd) = rx.recv() {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        for ev in answer(&cmd, model) {
            out.send(Msg::Event(ev));
        }
    }
    String::new()
}

fn answer(cmd: &Cmd, model: &Model) -> Vec<Event> {
    match cmd {
        Cmd::Refresh => initial(model),
        Cmd::FitTest => {
            std::thread::sleep(Duration::from_millis(1800));
            vec![Event::FitTest(true)]
        }
        Cmd::GroupScan => vec![Event::GroupFound {
            done: true,
            speakers: vec![([0x68, 0xF5, 0xB8, 1, 2, 3], -48), ([0x68, 0xF5, 0xB8, 4, 5, 6], -63)],
        }],
        Cmd::GroupMembers(m) => vec![Event::GroupStatus {
            master: true,
            max: 4,
            speakers: m
                .iter()
                .map(|x| GroupSpeaker { state: 1, channel: x.channel, mac: x.mac })
                .collect(),
        }],
        Cmd::Mic(MicCmd::CheckCard(t)) => {
            let job = |result, detail| {
                Event::Mic(MicEvent::CardJob { tx: *t, action: 3, result, detail })
            };
            vec![job(0, 60), job(1, 0)]
        }
        _ => State::expected(cmd, model),
    }
}

pub(super) fn initial(m: &Model) -> Vec<Event> {
    let cell = |p: u8, slot: Slot| {
        m.battery.contains(&slot).then_some(Cell { percent: Some(p), charging: false })
    };
    let mut v = vec![Event::Firmware("600".into())];
    if !m.mic {
        v.push(Event::Battery {
            left: cell(82, Slot::L),
            right: cell(79, Slot::R),
            case: cell(64, Slot::C),
        });
    }
    if m.dongle {
        v.push(Event::DongleFirmware("120".into()));
    }
    if let Some(n) = &m.noise {
        v.push(Event::Noise(NoiseMode::Anc));
        if !n.anc.is_empty() {
            v.push(Event::AncLevel(5));
        }
        if !n.trans.is_empty() {
            v.push(Event::TransLevel(3.min(*n.trans.last().unwrap())));
        }
    }
    if let Some(e) = &m.eq {
        v.push(Event::Eq(e.presets.first().map_or(eq::HIFI, |p| p.idx)));
        if e.custom {
            v.push(Event::CustomEq([4, 3, 1, 0, -1, 0, 2, 3, 2, 1]));
        }
    }
    let touch = |spec: &crate::model::KeySpec| -> Vec<(u8, u8, u8)> {
        let mut out = Vec::new();
        for s in &spec.sides {
            for (i, k) in s.keys.iter().enumerate() {
                out.push((s.side, *k, spec.actions[(i + 1) % spec.actions.len()].v));
            }
        }
        out
    };
    if let Some(t) = &m.touch {
        v.push(Event::TouchKeys(touch(t)));
        v.push(Event::TouchSwitch(true));
    }
    if let Some(t) = &m.tap {
        v.push(Event::TapKeys(touch(t)));
        v.push(Event::TapSwitch(true));
    }
    for (have, ev) in [
        (m.bass.is_some(), Event::Bass(1)),
        (m.gain.is_some(), Event::Gain(1)),
        (m.hearing.is_some(), Event::Hearing(0)),
        (m.game, Event::Game(false)),
        (m.dual, Event::Dual(true)),
        (!m.codecs.is_empty(), Event::Codec(if m.codecs.contains(&Codec::Multi) { Codec::Multi } else { Codec::AacSbc })),
        (m.language, Event::English(true)),
        (m.in_ear, Event::InEar(true)),
        (m.ding.is_some(), Event::Ding(3)),
        (m.anc_cycle, Event::AncCycle(Cycle { anc: true, wind: false, normal: true, trans: true })),
        (m.spatial, Event::Spatial(1)),
        (m.spatial, Event::SpatialScene(1)),
        (m.spatial_switch, Event::SpatialSwitch(false)),
        (m.head_control, Event::HeadControl(false)),
        (m.ear_adaptive, Event::EarAdaptive(true)),
        (m.dynamic_eq, Event::DynamicEq(false)),
        (m.hide_search, Event::HideSearch(false)),
        (m.pro_mic, Event::ProMicActivated(true)),
        (m.pro_mic, Event::ProMic(false)),
        (m.group, Event::Group { on: true, stereo: false }),
        (m.group, Event::GroupStatus {
            master: true,
            max: 4,
            speakers: vec![GroupSpeaker { state: 1, channel: 0, mac: [0x68, 0xF5, 0xB8, 1, 2, 3] }],
        }),
    ] {
        if have {
            v.push(ev);
        }
    }
    if m.mic {
        use MicTarget::*;
        let c = |p| Some(Cell { percent: Some(p), charging: false });
        let mut e = vec![
            MicEvent::Battery([c(88), c(74), c(71), c(93)]),
            MicEvent::Channel(0),
            MicEvent::PhoneSpeaker(false),
            MicEvent::CameraPower(true),
            MicEvent::Timecode(Timecode { mode: 0, io: 1, fps: 2, realtime: true }),
            MicEvent::Gain(Rx, 12),
            MicEvent::AutoOff(Rx, true),
            MicEvent::Led(Rx, true),
            MicEvent::Cards([
                Card { minutes: Some((840, 1320)), health: 2 },
                Card { minutes: None, health: 0 },
            ]),
        ];
        for t in [MicTarget::Tx1, MicTarget::Tx2] {
            e.extend([
                MicEvent::Tx { tx: t, connected: true, external: false, signal: 4 },
                MicEvent::Mute(t, false),
                MicEvent::Record(t, false),
                MicEvent::Noise(t, 1),
                MicEvent::Gain(t, 12),
                MicEvent::Tone(t, 1),
                MicEvent::AutoOff(t, true),
                MicEvent::Led(t, true),
                MicEvent::LoopRecord(t, false),
                MicEvent::AutoRecord(t, false),
                MicEvent::Float32(t, false),
                MicEvent::Remote(t, 0),
            ]);
        }
        v.extend(e.into_iter().map(Event::Mic));
    }
    v
}
