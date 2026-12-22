//! Extra commands and reports of the AURAMIC wireless microphone (carried in V2 frames).

use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum MicTarget {
    Rx = 0,
    Tx1 = 1,
    Tx2 = 2,
}

impl MicTarget {
    pub const TX: [MicTarget; 2] = [MicTarget::Tx1, MicTarget::Tx2];

    pub fn label(self) -> &'static str {
        match self {
            MicTarget::Rx => "Receiver",
            MicTarget::Tx1 => "Transmitter 1",
            MicTarget::Tx2 => "Transmitter 2",
        }
    }

    fn from(b: u8) -> Option<Self> {
        [MicTarget::Rx, MicTarget::Tx1, MicTarget::Tx2].into_iter().find(|t| *t as u8 == b)
    }
}

/// Timecode settings: `mode` 0 off, 1 output, 2 input; `io` is the output type 1–3.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Timecode {
    pub mode: u8,
    pub io: u8,
    pub fps: u8,
    /// Count from the real-time clock instead of zero.
    pub realtime: bool,
}

pub const FRAME_RATES: [&str; 9] =
    ["23.98", "24", "25", "29.97", "29.97 DF", "30", "30 DF", "50", "60"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MicCmd {
    Mute(MicTarget, bool),
    Record(MicTarget, bool),
    FormatCard(MicTarget),
    CheckCard(MicTarget),
    /// 0 off, 1 weak, 2 medium, 3 strong.
    Noise(MicTarget, u8),
    /// 0–24; step 0 is −12 dB and every step adds 1 dB on the receiver scale.
    Gain(MicTarget, u8),
    Tone(MicTarget, u8),
    /// 0 stereo, 1 mono, 2 safety track.
    Channel(u8),
    AutoOff(MicTarget, bool),
    Led(MicTarget, bool),
    LoopRecord(MicTarget, bool),
    AutoRecord(MicTarget, bool),
    PhoneSpeaker(bool),
    CameraPower(bool),
    /// true = 32-bit float.
    Float32(MicTarget, bool),
    /// 0 off, 1 phone, 2 Sony camera.
    Remote(MicTarget, u8),
    Timecode(Timecode),
    CameraSync,
    Meter(bool),
    CardTime,
}

impl MicCmd {
    pub fn payload(&self) -> Option<Vec<u8>> {
        let b = |v: bool| v as u8;
        Some(match *self {
            MicCmd::Mute(t, v) => vec![0x5B, t as u8, b(v)],
            MicCmd::Record(t, v) => vec![0x77, t as u8, b(v)],
            MicCmd::FormatCard(t) => vec![0x77, t as u8, 2],
            MicCmd::CheckCard(t) => vec![0x77, t as u8, 3],
            MicCmd::Noise(t, v) => vec![0x54, t as u8, v.min(3)],
            MicCmd::Gain(t, v) => vec![0x55, t as u8, v.min(24)],
            MicCmd::Tone(t, v) => vec![0x58, t as u8, v],
            MicCmd::Channel(v) => vec![0x5D, v],
            MicCmd::AutoOff(t, v) => vec![0x5A, t as u8, b(v)],
            MicCmd::Led(t, v) => vec![0x59, t as u8, b(v)],
            MicCmd::LoopRecord(t, v) => vec![0x7B, t as u8, b(v)],
            MicCmd::AutoRecord(t, v) => vec![0x5C, t as u8, b(v)],
            MicCmd::PhoneSpeaker(v) => vec![0x60, b(v)],
            MicCmd::CameraPower(v) => vec![0x5E, b(v)],
            MicCmd::Float32(t, v) => vec![0x56, t as u8, b(v)],
            MicCmd::Remote(t, v) => {
                vec![0x72, t as u8, v.min(2), b(v != 0)]
            }
            MicCmd::Timecode(t) => vec![0x63, t.mode, t.io, t.fps, b(t.realtime)],
            MicCmd::CameraSync => vec![0x7E, 1],
            MicCmd::Meter(v) => vec![0x7D, b(v)],
            MicCmd::CardTime => vec![0xFA, 0x7A],
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Card {
    /// Minutes of recording time: (left, total). None without a card.
    pub minutes: Option<(u16, u16)>,
    /// 1 replace the card, 2 normal, 3 limited, 0 unknown.
    pub health: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MicEvent {
    /// Receiver, transmitter 1, transmitter 2, charging dock.
    Battery([Option<Cell>; 4]),
    Tx { tx: MicTarget, connected: bool, external: bool, signal: u8 },
    Mute(MicTarget, bool),
    Record(MicTarget, bool),
    /// Card job: action 2 format, 3 check; result 0 running, 1 done, 2 failed; percent while running.
    CardJob { tx: MicTarget, action: u8, result: u8, detail: u8 },
    Noise(MicTarget, u8),
    Gain(MicTarget, u8),
    Tone(MicTarget, u8),
    Channel(u8),
    AutoOff(MicTarget, bool),
    Led(MicTarget, bool),
    LoopRecord(MicTarget, bool),
    AutoRecord(MicTarget, bool),
    PhoneSpeaker(bool),
    CameraPower(bool),
    Float32(MicTarget, bool),
    Remote(MicTarget, u8),
    Timecode(Timecode),
    Cards([Card; 2]),
    /// Input levels: transmitter 1, transmitter 2 (0–100).
    Meter(u8, u8),
}

/// Handles microphone report types; returns false for the ones shared with earphones.
pub fn parse(t: u8, v: &[u8], out: &mut Vec<Event>) -> bool {
    let tx = v.first().and_then(|b| MicTarget::from(*b));
    let two = v.get(1).copied();
    let flag = |f: fn(MicTarget, bool) -> MicEvent| match (tx, two) {
        (Some(t), Some(x)) => Some(f(t, x == 1)),
        _ => None,
    };
    let num = |f: fn(MicTarget, u8) -> MicEvent| match (tx, two) {
        (Some(t), Some(x)) => Some(f(t, x)),
        _ => None,
    };
    let ev = match t {
        0x51 if v.len() >= 4 => Some(MicEvent::Battery([cell(v[0]), cell(v[1]), cell(v[2]), cell(v[3])])),
        0x52 if v.len() >= 5 => Some(MicEvent::Meter(v[1], v[2])),
        0x53 => {
            for c in v.chunks_exact(5) {
                if let Some(tx) = MicTarget::from(c[0]) {
                    out.push(Event::Mic(MicEvent::Tx {
                        tx,
                        connected: c[1] == 1,
                        external: c[2] == 1,
                        signal: c[3],
                    }));
                }
            }
            None
        }
        0x54 => num(MicEvent::Noise),
        0x55 => num(MicEvent::Gain),
        0x56 => flag(MicEvent::Float32),
        0x58 => num(MicEvent::Tone),
        0x59 => flag(MicEvent::Led),
        0x5A => flag(MicEvent::AutoOff),
        0x5B => flag(MicEvent::Mute),
        0x5C => flag(MicEvent::AutoRecord),
        0x5D => v.first().map(|x| MicEvent::Channel(*x)),
        0x5E => v.first().map(|x| MicEvent::CameraPower(*x == 1)),
        0x60 => v.first().map(|x| MicEvent::PhoneSpeaker(*x == 1)),
        0x63 if v.len() >= 4 => Some(MicEvent::Timecode(Timecode {
            mode: v[0],
            io: v[1],
            fps: v[2],
            realtime: v[3] == 1,
        })),
        0x72 => match (tx, two, v.get(2)) {
            (Some(t), Some(x), Some(s)) => Some(MicEvent::Remote(t, if *s == 1 { x } else { 0 })),
            _ => None,
        },
        0x77 => match (tx, v.len()) {
            (Some(tx), 2) if v[1] < 2 => Some(MicEvent::Record(tx, v[1] == 1)),
            (Some(tx), 2) => Some(MicEvent::CardJob { tx, action: v[1], result: 0, detail: 0 }),
            (Some(tx), n) if n >= 3 => {
                if v[1] < 2 && v[2] == 1 {
                    out.push(Event::Mic(MicEvent::Record(tx, v[1] == 1)));
                }
                Some(MicEvent::CardJob {
                    tx,
                    action: v[1],
                    result: v[2],
                    detail: v.get(3).copied().unwrap_or(0),
                })
            }
            _ => None,
        },
        0x7A if v.len() >= 8 => {
            let card = |i: usize| {
                let w = |o: usize| u16::from_be_bytes([v[o], v[o + 1]]);
                let (left, total) = (w(i * 4), w(i * 4 + 2));
                Card {
                    minutes: (left != 0xFFFF && total != 0xFFFF).then_some((left, total)),
                    health: v.get(8 + i).copied().unwrap_or(0),
                }
            };
            Some(MicEvent::Cards([card(0), card(1)]))
        }
        0x7B => flag(MicEvent::LoopRecord),
        0x50..=0x7E => None,
        _ => return false,
    };
    out.extend(ev.map(Event::Mic));
    true
}
