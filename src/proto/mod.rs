//! Commands, reports and the wire formats that carry them.

mod f8;
mod mic;
mod v1;
mod v2;
mod zt;

pub use mic::{Card, MicCmd, MicEvent, MicTarget, Timecode, FRAME_RATES};

use crate::model::{Codec, Model, Proto};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoiseMode {
    Anc,
    Wind,
    Normal,
    Trans,
    Adaptive,
    Extreme,
    AdaptiveDynamic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindTarget {
    Off,
    Left,
    Right,
    Both,
}

/// EQ slot numbers used by the interface (the wire order differs per protocol).
pub mod eq {
    pub const POP: u8 = 0;
    pub const HIFI: u8 = 1;
    pub const ROCK: u8 = 2;
    pub const LIGHT: u8 = 3;
    pub const CUSTOM: u8 = 4;
    pub const BASS: u8 = 5;
}

pub const EQ_BANDS: [&str; 10] =
    ["20", "100", "300", "500", "1k", "2k", "3k", "5k", "8k", "15k"];
pub const EQ_LIMIT: i8 = 6;

/// Noise modes the on-ear noise control steps through.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Cycle {
    pub anc: bool,
    pub wind: bool,
    pub normal: bool,
    pub trans: bool,
}


#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    pub channel: u8,
    pub mac: [u8; 6],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cmd {
    /// Ask for everything the model can report.
    Refresh,
    PollBattery,
    Noise(NoiseMode),
    /// Raw payload, for models that leave adaptive mode in their own way.
    Payload(Vec<u8>),
    AncLevel(u8),
    TransLevel(u8),
    Eq(u8),
    Bass(u8),
    CustomEq([i8; 10]),
    Gain(u8),
    Hearing(u8),
    Game(bool),
    Dual(bool),
    Codec(Codec),
    Find(FindTarget),
    TouchSwitch(bool),
    TouchKey { side: u8, key: u8, value: u8 },
    TapSwitch(bool),
    TapKey { side: u8, key: u8, value: u8 },
    /// true = English voice prompts.
    English(bool),
    InEar(bool),
    Ding(u8),
    AncCycle(Cycle),
    /// 0 off, 1 head tracking, 2 fixed.
    Spatial(u8),
    /// 0 TV, 1 music, 2 movie, 3 game.
    SpatialScene(u8),
    SpatialSwitch(bool),
    HeadControl(bool),
    EarAdaptive(bool),
    DynamicEq(bool),
    HideSearch(bool),
    ProMicActivate(bool),
    ProMic(bool),
    FitTest,
    Group { on: bool, stereo: bool },
    GroupScan,
    GroupMembers(Vec<Member>),
    SyncTime,
    Mic(MicCmd),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub percent: Option<u8>,
    pub charging: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ack {
    Ok,
    BadChecksum,
    Unknown,
    BadValue,
    Unsupported,
    Busy,
    TxMissing,
    CardUnusable,
    CardLimited,
}

impl Ack {
    pub fn from_code(c: u16) -> Ack {
        match c {
            0 => Ack::Ok,
            1 => Ack::BadChecksum,
            2 => Ack::Unknown,
            3 => Ack::BadValue,
            5 => Ack::Busy,
            6 => Ack::TxMissing,
            0x7701 => Ack::CardUnusable,
            0x7702 => Ack::CardLimited,
            _ => Ack::Unsupported,
        }
    }

    pub fn message(self) -> &'static str {
        match self {
            Ack::Ok => "Done",
            Ack::BadChecksum => "The command was damaged on the way. Try again.",
            Ack::Unknown => "This firmware does not know that setting",
            Ack::BadValue => "The device rejected that value",
            Ack::Unsupported => "The device can't switch to that right now",
            Ack::Busy => "The device is busy. Try again in a moment.",
            Ack::TxMissing => "That transmitter is not connected",
            Ack::CardUnusable => "The storage card can't be used",
            Ack::CardLimited => "The storage card limits this function",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupSpeaker {
    pub state: u8,
    pub channel: u8,
    pub mac: [u8; 6],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Battery { left: Option<Cell>, right: Option<Cell>, case: Option<Cell> },
    Firmware(String),
    DongleFirmware(String),
    Noise(NoiseMode),
    AncLevel(u8),
    TransLevel(u8),
    Eq(u8),
    Bass(u8),
    CustomEq([i8; 10]),
    Gain(u8),
    Hearing(u8),
    Game(bool),
    Dual(bool),
    Codec(Codec),
    Find(FindTarget),
    TouchSwitch(bool),
    TouchKeys(Vec<(u8, u8, u8)>),
    TapSwitch(bool),
    TapKeys(Vec<(u8, u8, u8)>),
    English(bool),
    InEar(bool),
    Ding(u8),
    AncCycle(Cycle),
    Spatial(u8),
    SpatialScene(u8),
    SpatialSwitch(bool),
    HeadControl(bool),
    EarAdaptive(bool),
    DynamicEq(bool),
    HideSearch(bool),
    ProMicActivated(bool),
    ProMic(bool),
    FitTest(bool),
    Group { on: bool, stereo: bool },
    GroupStatus { master: bool, max: u8, speakers: Vec<GroupSpeaker> },
    GroupFound { done: bool, speakers: Vec<([u8; 6], i8)> },
    TimeRequest,
    Ack { seq: u8, result: Ack },
    Mic(MicEvent),
}

/// Local wall-clock time as the devices expect it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Clock {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

impl Clock {
    /// Such as "23 Dec 2026, 04:10".
    pub fn text(&self) -> String {
        const MONTHS: [&str; 12] =
            ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
        let month = MONTHS[(self.month.clamp(1, 12) - 1) as usize];
        format!("{} {month} {}, {:02}:{:02}", self.day, self.year, self.hour, self.minute)
    }
}

/// Encoder and stream decoder for one connection.
pub struct Wire {
    model: &'static Model,
    seq: u8,
    rx: Vec<u8>,
}

impl Wire {
    pub fn new(model: &'static Model) -> Self {
        Self { model, seq: 0, rx: Vec::new() }
    }

    /// Frames for a command, or an empty list when the protocol has no such command.
    pub fn encode(&mut self, cmd: &Cmd, now: Clock) -> Vec<Vec<u8>> {
        match self.model.proto {
            Proto::V2 => {
                let payloads = match cmd {
                    Cmd::Mic(c) => c.payload().into_iter().collect(),
                    _ => v2::payloads(cmd, self.model, now),
                };
                payloads
                    .into_iter()
                    .map(|p| {
                        let f = v2::frame(self.seq, &p);
                        self.seq = self.seq.wrapping_add(1);
                        f
                    })
                    .collect()
            }
            Proto::V1 => v1::frames(cmd, self.model),
            Proto::F8 | Proto::Explorer => f8::frames(cmd, self.model),
            Proto::Zt231 | Proto::Zt229 | Proto::Zt219 => zt::frames(cmd, self.model),
            Proto::None => Vec::new(),
        }
    }

    pub fn feed(&mut self, data: &[u8]) -> Vec<Event> {
        self.rx.extend_from_slice(data);
        let mut out = Vec::new();
        loop {
            let step = match self.model.proto {
                Proto::V2 => v2::take(&self.rx),
                Proto::V1 => v1::take(&self.rx),
                Proto::F8 | Proto::Explorer => f8::take(&self.rx),
                Proto::Zt231 | Proto::Zt229 | Proto::Zt219 => zt::take(&self.rx),
                Proto::None => Take::Skip(self.rx.len()),
            };
            match step {
                Take::Need => break,
                Take::Skip(0) => break,
                Take::Skip(n) => {
                    self.rx.drain(..n.min(self.rx.len()));
                }
                Take::Frame(n) => {
                    let frame: Vec<u8> = self.rx.drain(..n).collect();
                    match self.model.proto {
                        Proto::V2 => v2::parse(&frame, self.model, &mut out),
                        Proto::V1 => v1::parse(&frame, &mut out),
                        Proto::F8 | Proto::Explorer => f8::parse(&frame, &mut out),
                        Proto::Zt231 | Proto::Zt229 | Proto::Zt219 => {
                            zt::parse(&frame, self.model.proto, &mut out)
                        }
                        Proto::None => {}
                    }
                }
            }
        }
        // A frame never gets this long: drop a stream that lost its framing.
        if self.rx.len() > 1024 {
            self.rx.clear();
        }
        out
    }

    /// Forget a half-received frame, for example after a pause in the stream.
    pub fn drop_partial(&mut self) {
        self.rx.clear();
    }
}

/// Outcome of looking for a frame at the start of the receive buffer.
pub(crate) enum Take {
    Need,
    Skip(usize),
    Frame(usize),
}

pub(crate) fn sum(b: &[u8]) -> u8 {
    b.iter().fold(0u8, |a, &x| a.wrapping_add(x))
}

/// Battery byte: bit 7 is "charging", 0x7F means the part is out of reach.
pub(crate) fn cell(b: u8) -> Option<Cell> {
    let v = b & 0x7F;
    Some(Cell { percent: (v <= 100).then_some(v), charging: b & 0x80 != 0 && v <= 100 })
}

/// Signed equalizer gain stored as sign and magnitude.
pub(crate) fn eq_byte(v: i8) -> u8 {
    let v = v.clamp(-EQ_LIMIT, EQ_LIMIT);
    if v < 0 {
        0x80 | v.unsigned_abs()
    } else {
        v as u8
    }
}

pub(crate) fn eq_value(b: u8) -> i8 {
    let m = (b & 0x7F).min(EQ_LIMIT as u8) as i8;
    if b & 0x80 != 0 {
        -m
    } else {
        m
    }
}

pub(crate) fn eq_values(b: &[u8]) -> Option<[i8; 10]> {
    let mut v = [0i8; 10];
    for (o, b) in v.iter_mut().zip(b.get(..10)?) {
        *o = eq_value(*b);
    }
    Some(v)
}

/// Touch reports of the common protocols: (side << 4 | key, action) pairs.
pub(crate) fn key_pairs(b: &[u8]) -> Vec<(u8, u8, u8)> {
    b.chunks_exact(2).map(|p| (p[0] >> 4, p[0] & 0x0F, p[1])).collect()
}

pub(crate) fn version_digits(b: &[u8]) -> String {
    b.iter().map(|x| x.to_string()).collect()
}

#[cfg(test)]
mod golden;
