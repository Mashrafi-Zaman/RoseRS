//! Screens of the AURAMIC wireless microphone.

use eframe::egui::{vec2, Rounding, Sense, Ui};

use std::time::{Duration, Instant};

use crate::app::{Act, Acts, Dialog, Draft};
use crate::model::Kind;
use crate::proto::*;
use crate::state::{MicState, TxState};
use crate::ui::icons::Icon;
use crate::ui::kit::*;
use crate::ui::*;

const TONES: [&str; 7] = [
    "Off",
    "Hi-Fi",
    "Dynamic",
    "Vocal",
    "Airy",
    "Low cut 80 Hz",
    "Low cut 160 Hz",
];

fn send(acts: &Acts, c: MicCmd) {
    acts.send(Cmd::Mic(c));
}

/// Draws one card per transmitter, side by side.
fn both(ui: &mut Ui, key: &str, s: &MicState, add: impl Fn(&mut Ui, MicTarget, &TxState)) {
    pair(
        ui,
        key,
        |ui| add(ui, MicTarget::Tx1, &s.units[1]),
        |ui| add(ui, MicTarget::Tx2, &s.units[2]),
    );
}

fn level(ui: &mut Ui, v: u8) {
    let p = palette();
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 8.0), Sense::hover());
    ui.painter().rect_filled(r, Rounding::same(4.0), p.surface_container_highest);
    let w = r.width() * (v.min(100) as f32 / 100.0);
    if w > 4.0 {
        let c = if v > 90 { p.danger } else { p.success };
        ui.painter().rect_filled(r.with_max_x(r.left() + w), Rounding::same(4.0), c);
    }
}

pub fn overview(ui: &mut Ui, s: &MicState, acts: &Acts) {
    both(ui, "tx", s, |ui, t, u| {
        let sub = match u.connected {
            Some(true) if u.external => "Connected · external microphone",
            Some(true) => "Connected · built-in microphone",
            Some(false) => "Not connected",
            None => "",
        };
        section(ui, Icon::Device(Kind::Mic), t.label(), sub);
        if let Some((a, b)) = s.meter {
            level(ui, if t == MicTarget::Tx1 { a } else { b });
        }
        if let Some(v) = toggle(ui, "Mute", "Stops this microphone", u.mute) {
            send(acts, MicCmd::Mute(t, v));
        }
        separator(ui);
        if let Some(v) = toggle(ui, "Record inside", "Saves to the transmitter's card", u.record) {
            send(acts, MicCmd::Record(t, v));
        }
    });
    card(ui, |ui| {
        section(ui, Icon::Sound, "Receiver output", "How both microphones are mixed");
        let sel = s.channel.map(|v| v as usize);
        if let Some(i) = choices(ui, "channel", &["Stereo", "Mono", "Safety track"], sel, 3) {
            send(acts, MicCmd::Channel(i as u8));
        }
    });
}

fn gain(ui: &mut Ui, t: MicTarget, v: Option<u8>, acts: &Acts) {
    let p = palette();
    row(ui, "Gain", "", 80.0, |ui| {
        let text = v.map_or("–".into(), |v| format!("{v} / 24"));
        ui.label(mono_text(&text, 12.4, p.on_surface));
    });
    if let Some(v) = steps(ui, ("gain", t as u8), v, 24) {
        send(acts, MicCmd::Gain(t, v));
    }
}

pub fn sound(ui: &mut Ui, s: &MicState, acts: &Acts) {
    let p = palette();
    both(ui, "sound", s, |ui, t, u| {
        section(ui, Icon::Device(Kind::Mic), t.label(), "");
        gain(ui, t, u.gain, acts);
        ui.add_space(8.0);
        ui.label(medium_text("Noise reduction", 12.6, p.on_surface));
        ui.add_space(4.0);
        let names = ["Off", "Weak", "Medium", "Strong"];
        if let Some(i) = choices(ui, "noise", &names, u.noise.map(|v| v as usize), 4) {
            // 32-bit recording only works without noise reduction.
            if i > 0 && u.float32 == Some(true) {
                acts.push(Act::Hint("Switch recording to 24-bit first".into()));
            } else {
                send(acts, MicCmd::Noise(t, i as u8));
            }
        }
        ui.add_space(8.0);
        row(ui, "Tone", "", 170.0, |ui| {
            let sel = u.tone.map(|v| v as usize);
            if let Some(i) = dropdown(ui, "tone", &TONES, sel, "–", 170.0) {
                send(acts, MicCmd::Tone(t, i as u8));
            }
        });
    });
    pair(
        ui,
        "rx",
        |ui| {
            section(ui, Icon::Volume, "Receiver", "");
            gain(ui, MicTarget::Rx, s.units[0].gain, acts);
        },
        |ui| {
            section(ui, Icon::Volume, "Phone", "");
            if let Some(v) = toggle(
                ui,
                "Phone speaker",
                "Keeps the phone's own speaker on while the receiver is plugged in",
                s.phone_speaker,
            ) {
                send(acts, MicCmd::PhoneSpeaker(v));
            }
        },
    );
}

pub fn controls(ui: &mut Ui, s: &MicState, draft: &mut Draft, acts: &Acts) {
    both(ui, "record", s, |ui, t, u| {
        section(ui, Icon::Device(Kind::Mic), t.label(), "");
        if let Some(v) = toggle(ui, "Record automatically", "Starts when it turns on", u.auto_record) {
            send(acts, MicCmd::AutoRecord(t, v));
        }
        separator(ui);
        if let Some(v) =
            toggle(ui, "Loop recording", "Replaces the oldest files when the card is full", u.loop_record)
        {
            send(acts, MicCmd::LoopRecord(t, v));
        }
        separator(ui);
        row(ui, "Format", "", 170.0, |ui| {
            let sel = u.float32.map(usize::from);
            if let Some(i) = dropdown(ui, "format", &["48 kHz / 24-bit", "48 kHz / 32-bit float"], sel, "–", 170.0) {
                if u.record == Some(true) {
                    acts.push(Act::Hint("Stop recording before changing the format".into()));
                } else if i == 1 && u.noise.is_some_and(|n| n > 0) {
                    acts.push(Act::Ask(Dialog {
                        title: "Turn off noise reduction?".into(),
                        body: "32-bit float recording only works with noise reduction off.".into(),
                        confirm: "Switch",
                        danger: false,
                        act: vec![
                            Act::Send(Cmd::Mic(MicCmd::Noise(t, 0))),
                            Act::Send(Cmd::Mic(MicCmd::Float32(t, true))),
                        ],
                    }));
                } else {
                    send(acts, MicCmd::Float32(t, i == 1));
                }
            }
        });
        separator(ui);
        storage(ui, t, u, acts);
        separator(ui);
        row(ui, "Remote control", "", 170.0, |ui| {
            let sel = u.remote.map(|v| v as usize);
            if let Some(i) = dropdown(ui, "remote", &["Off", "Phone camera", "Sony camera"], sel, "–", 170.0) {
                let other = &s.units[if t == MicTarget::Tx1 { 2 } else { 1 }];
                let body = match i {
                    _ if i > 0 && other.remote.is_some_and(|r| r > 0) => {
                        acts.push(Act::Hint("Only one transmitter can be a remote".into()));
                        return;
                    }
                    0 => return send(acts, MicCmd::Remote(t, 0)),
                    1 => "This transmitter is muted while it is a remote. Pair it in your phone's Bluetooth settings afterwards.",
                    _ => "This transmitter is muted while it is a remote. The connection to this app ends; restart the receiver to get it back.",
                };
                acts.push(Act::Ask(Dialog {
                    title: "Use as a remote?".into(),
                    body: body.into(),
                    confirm: "Switch",
                    danger: false,
                    act: vec![Act::Send(Cmd::Mic(MicCmd::Remote(t, i as u8)))],
                }));
            }
        });
    });
    timecode(ui, s, draft, acts);
    card(ui, |ui| {
        section(ui, Icon::Power, "Power and lights", "");
        if let Some(v) = toggle(ui, "Follow the camera", "Turns on and off with the camera", s.camera_power) {
            let input = s.timecode.is_some_and(|t| t.mode == 2);
            if v && input {
                acts.push(Act::Hint("Not available while timecode is set to input".into()));
            } else {
                send(acts, MicCmd::CameraPower(v));
            }
        }
        for t in [MicTarget::Rx, MicTarget::Tx1, MicTarget::Tx2] {
            let u = &s.units[t as usize];
            separator(ui);
            if let Some(v) = toggle(ui, &format!("{} switches itself off", t.label()), "", u.auto_off) {
                send(acts, MicCmd::AutoOff(t, v));
            }
            separator(ui);
            if let Some(v) = toggle(ui, &format!("{} light", t.label()), "", u.led) {
                send(acts, MicCmd::Led(t, v));
            }
        }
    });
}

fn storage(ui: &mut Ui, t: MicTarget, u: &TxState, acts: &Acts) {
    let time = |m: u16| format!("{} h {:02} min", m / 60, m % 60);
    let sub = match (&u.job, &u.card) {
        (Some((2, _)), _) => "Formatting…".to_owned(),
        (Some((_, pc)), _) => format!("Checking… {pc}%"),
        (_, Some(Card { minutes: Some((left, total)), health })) => {
            let health = match health {
                1 => " · replace this card",
                2 => " · card is fine",
                3 => " · works with limits",
                _ => "",
            };
            format!("{} left of {}{health}", time(*left), time(*total))
        }
        _ => "No card".to_owned(),
    };
    let ready = u.job.is_none() && u.card.is_some_and(|c| c.minutes.is_some());
    row(ui, "Storage card", &sub, 168.0, |ui| {
        if ui.add(m3_tonal_button("Format", vec2(78.0, 32.0), ready)).clicked() && ready {
            acts.push(Act::Ask(Dialog {
                title: format!("Format the card in {}?", t.label().to_lowercase()),
                body: "This erases every recording on the card. It can't be undone.".into(),
                confirm: "Erase",
                danger: true,
                act: vec![Act::Send(Cmd::Mic(MicCmd::FormatCard(t)))],
            }));
        }
        if ui.add(m3_tonal_button("Check", vec2(74.0, 32.0), ready)).clicked() && ready {
            send(acts, MicCmd::CheckCard(t));
        }
    });
}

/// Counting rate, frames in a full second and drop-frame, in the order of `FRAME_RATES`.
const RATES: [(f64, u64, bool); 9] = [
    (24000.0 / 1001.0, 24, false),
    (24.0, 24, false),
    (25.0, 25, false),
    (30000.0 / 1001.0, 30, false),
    (30000.0 / 1001.0, 30, true),
    (30.0, 30, false),
    (30.0, 30, true),
    (50.0, 50, false),
    (60.0, 60, false),
];

/// The running timecode as the receiver counts it: from the last reset, or the time of day.
fn timecode_text(t: Timecode, since_reset: f64, day: f64) -> String {
    let (rate, full, drop) = RATES[(t.fps as usize).min(RATES.len() - 1)];
    let mut frame = if t.realtime {
        return clock_text(day as u64, ((day.fract()) * full as f64) as u64);
    } else {
        (since_reset * rate) as u64
    };
    if drop {
        // Two numbers are skipped each minute, except every tenth.
        let (tens, rest) = (frame / 17982, frame % 17982);
        frame += 18 * tens + 2 * (rest.max(2) - 2).div_euclid(1798);
    }
    clock_text(frame / full, frame % full)
}

fn clock_text(s: u64, frame: u64) -> String {
    format!("{:02}:{:02}:{:02}:{frame:02}", s / 3600 % 24, s / 60 % 60, s % 60)
}

fn readout(ui: &mut Ui, text: &str) {
    let p = palette();
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::hover());
    ui.painter().rect_filled(r, Rounding::same(16.0), p.surface_container_high);
    text_in(ui, r, text, font_mono(26.0), p.on_surface);
    ui.ctx().request_repaint_after(Duration::from_millis(40));
}

fn timecode(ui: &mut Ui, s: &MicState, draft: &mut Draft, acts: &Acts) {
    let p = palette();
    card(ui, |ui| {
        section(
            ui,
            Icon::Clock,
            "Timecode",
            "Keeps cameras and recorders in step. The signal is loud noise: don't listen to it.",
        );
        let now = s.timecode.unwrap_or(Timecode { mode: 0, io: 1, fps: 2, realtime: true });
        let sel = s.timecode.map(|t| t.mode as usize);
        let set = |t: Timecode| send(acts, MicCmd::Timecode(t));
        if let Some(i) = choices(ui, "tc", &["Off", "Output", "Input"], sel, 3) {
            let linked = s.units[1..].iter().any(|u| u.connected == Some(true));
            if i > 0 && !linked {
                acts.push(Act::Hint("Connect a transmitter first".into()));
            } else {
                set(Timecode { mode: i as u8, io: now.io.clamp(1, if i == 2 { 1 } else { 3 }), ..now });
            }
        }
        if now.mode == 0 {
            return;
        }
        ui.add_space(6.0);
        row(ui, "Frame rate", "Must match the other device", 150.0, |ui| {
            let sel = Some(now.fps as usize);
            if let Some(i) = dropdown(ui, "fps", &FRAME_RATES, sel, "–", 150.0) {
                set(Timecode { fps: i as u8, ..now });
            }
        });
        separator(ui);
        let since = *draft.timecode.get_or_insert_with(Instant::now);
        ui.add_space(8.0);
        readout(ui, &timecode_text(now, since.elapsed().as_secs_f64(), crate::link::day_seconds()));
        ui.add_space(6.0);
        if let Some(i) = choices(
            ui,
            "count",
            &["Reset timecode", "Real-time clock"],
            now.realtime.then_some(1),
            2,
        ) {
            draft.timecode = Some(Instant::now());
            set(Timecode { realtime: i == 1, ..now });
        }
        ui.add_space(6.0);
        if now.mode == 1 {
            separator(ui);
            ui.add_space(6.0);
            ui.label(medium_text("Output signal", 12.6, p.on_surface));
            ui.add_space(4.0);
            let names = ["Type 1", "Type 2", "Type 3"];
            if let Some(i) = choices(ui, "io", &names, Some(now.io.saturating_sub(1) as usize), 3) {
                set(Timecode { io: i as u8 + 1, ..now });
            }
            let text = match now.io {
                1 => "3.5 mm and USB: timecode left, both microphones right",
                2 => "3.5 mm: microphones left and right. USB: timecode left, microphones right",
                _ => "3.5 mm and USB: timecode on both channels",
            };
            ui.label(body_text(text, 11.6, p.on_surface_variant));
        }
        ui.add_space(6.0);
        separator(ui);
        row(ui, "Camera sync", "For cameras that take timecode over USB", 220.0, |ui| {
            if ui.add(m3_tonal_button("Sync", vec2(80.0, 32.0), true)).clicked() {
                send(acts, MicCmd::CameraSync);
            }
            if ui.add(m3_tonal_button("Set the clock", vec2(120.0, 32.0), true)).clicked() {
                acts.send(Cmd::SyncTime);
                acts.push(Act::Toast("Sent this PC's time".into()));
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timecode_counts_like_a_camera() {
        let t = |fps, realtime| Timecode { mode: 1, io: 1, fps, realtime };
        assert_eq!(timecode_text(t(2, false), 61.5, 0.0), "00:01:01:12");
        assert_eq!(timecode_text(t(2, true), 5.0, 3661.25), "01:01:01:06");
        // Frame 1800 at 29.97 DF is the first of minute one and skips :00 and :01.
        let at = |f: f64| timecode_text(t(4, false), (f + 0.5) * 1001.0 / 30000.0, 0.0);
        assert_eq!(at(1799.0), "00:00:59:29");
        assert_eq!(at(1800.0), "00:01:00:02");
        assert_eq!(at(17982.0), "00:10:00:00");
    }
}
