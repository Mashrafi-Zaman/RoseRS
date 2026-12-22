//! What is known about the connected device.

use std::time::{Duration, Instant};

use crate::model::{Codec, Model};
use crate::proto::*;

#[derive(Debug, Clone, Default)]
pub struct TxState {
    pub connected: Option<bool>,
    pub external: bool,
    pub signal: u8,
    pub mute: Option<bool>,
    pub record: Option<bool>,
    pub noise: Option<u8>,
    pub gain: Option<u8>,
    pub tone: Option<u8>,
    pub auto_off: Option<bool>,
    pub led: Option<bool>,
    pub loop_record: Option<bool>,
    pub auto_record: Option<bool>,
    pub float32: Option<bool>,
    pub remote: Option<u8>,
    pub card: Option<Card>,
    /// Running card job: (action, percent).
    pub job: Option<(u8, u8)>,
}

#[derive(Debug, Clone, Default)]
pub struct MicState {
    pub battery: [Option<Cell>; 4],
    /// Receiver, transmitter 1, transmitter 2.
    pub units: [TxState; 3],
    pub channel: Option<u8>,
    pub phone_speaker: Option<bool>,
    pub camera_power: Option<bool>,
    pub timecode: Option<Timecode>,
    pub meter: Option<(u8, u8)>,
}

#[derive(Debug, Clone, Default)]
pub struct GroupState {
    pub on: Option<bool>,
    pub stereo: bool,
    pub master: Option<bool>,
    pub max: u8,
    pub speakers: Vec<GroupSpeaker>,
    pub found: Vec<([u8; 6], i8)>,
    pub searching: bool,
}

#[derive(Debug, Clone, Default)]
pub struct State {
    pub left: Option<Cell>,
    pub right: Option<Cell>,
    pub case: Option<Cell>,
    /// Tells from the readings whether the case is being charged.
    pub case_trend: CaseTrend,
    /// Earphones with a charging case (see `Event::Battery`).
    pub has_case: bool,
    /// The case level is from an earlier time.
    pub case_old: bool,
    /// When the case level was last measured.
    pub case_time: Option<String>,
    pub firmware: Option<String>,
    pub dongle: Option<String>,
    pub noise: Option<NoiseMode>,
    pub anc_level: Option<u8>,
    pub trans_level: Option<u8>,
    pub eq: Option<u8>,
    pub bass: Option<u8>,
    pub custom_eq: Option<[i8; 10]>,
    pub gain: Option<u8>,
    pub hearing: Option<u8>,
    pub game: Option<bool>,
    pub dual: Option<bool>,
    pub codec: Option<Codec>,
    pub find: Option<FindTarget>,
    pub touch: Option<bool>,
    pub touch_keys: Vec<(u8, u8, u8)>,
    pub tap: Option<bool>,
    pub tap_keys: Vec<(u8, u8, u8)>,
    pub english: Option<bool>,
    pub in_ear: Option<bool>,
    pub ding: Option<u8>,
    pub cycle: Option<Cycle>,
    pub spatial: Option<u8>,
    pub scene: Option<u8>,
    pub spatial_switch: Option<bool>,
    pub head_control: Option<bool>,
    pub ear_adaptive: Option<bool>,
    pub dynamic_eq: Option<bool>,
    pub hide_search: Option<bool>,
    pub pro_mic_active: Option<bool>,
    pub pro_mic: Option<bool>,
    pub fit: Option<bool>,
    pub group: GroupState,
    pub mic: MicState,
}

fn put_key(list: &mut Vec<(u8, u8, u8)>, k: (u8, u8, u8)) {
    match list.iter_mut().find(|x| x.0 == k.0 && x.1 == k.1) {
        Some(x) => x.2 = k.2,
        None => list.push(k),
    }
}

pub fn key_value(list: &[(u8, u8, u8)], side: u8, key: u8) -> Option<u8> {
    list.iter().find(|x| x.0 == side && x.1 == key).map(|x| x.2)
}

/// The case reports its level but not that it is plugged in, so that is read from the
/// level: while it feeds the earphones it can only rise when it has power itself.
#[derive(Clone, Debug, Default)]
pub struct CaseTrend {
    /// Last reading, and the lowest one since the level last fell.
    last: Option<(u8, u8)>,
    rose: Option<Instant>,
}

impl CaseTrend {
    /// Ignores a single step up, which may be rounding.
    const RISE: u8 = 2;
    /// Charging slows down near the top, so a pause this long is still normal.
    const PAUSE: Duration = Duration::from_secs(300);

    /// Takes a new reading. True when the case is charging.
    fn reading(&mut self, percent: u8, now: Instant) -> bool {
        let (last, low) = self.last.unwrap_or((percent, percent));
        if percent < last {
            *self = Self { last: Some((percent, percent)), rose: None };
            return false;
        }
        if percent > last && percent - low >= Self::RISE {
            self.rose = Some(now);
        }
        self.last = Some((percent, low));
        self.rose.is_some_and(|t| now.duration_since(t) < Self::PAUSE)
    }
}

impl State {
    /// Both earphones are connected and out of the case. Some settings need that.
    pub fn both_out(&self) -> bool {
        [self.left, self.right].iter().all(|c| c.is_some_and(|c| !c.charging))
    }

    pub fn version(&self) -> Option<u32> {
        self.firmware.as_ref()?.parse().ok()
    }

    /// True when the firmware is at least `since` (0 = always).
    pub fn at_least(&self, since: u32) -> bool {
        since == 0 || self.version().is_some_and(|v| v >= since)
    }

    pub fn apply(&mut self, ev: &Event) {
        match ev.clone() {
            Event::Battery { left, right, case } => {
                // 0% means the part did not answer.
                let real = |c: Option<Cell>| c.filter(|c| c.percent.is_some_and(|p| p > 0));
                self.left = real(left);
                self.right = real(right);
                // The case can only be measured through an earphone charging in it.
                let inside = [self.left, self.right].iter().flatten().any(|c| c.charging);
                if !self.has_case {
                    self.case = real(case);
                } else if let (true, Some(c)) = (inside, real(case)) {
                    let rising = c.percent.is_some_and(|p| self.case_trend.reading(p, Instant::now()));
                    self.case = Some(Cell { charging: c.charging || rising, ..c });
                    self.case_old = false;
                } else {
                    self.case_old = true;
                }
            }
            Event::Firmware(v) => self.firmware = Some(v),
            Event::DongleFirmware(v) => self.dongle = Some(v),
            Event::Noise(v) => self.noise = Some(v),
            Event::AncLevel(v) => self.anc_level = Some(v),
            Event::TransLevel(v) => self.trans_level = Some(v),
            Event::Eq(v) => self.eq = Some(v),
            Event::Bass(v) => self.bass = Some(v),
            Event::CustomEq(v) => self.custom_eq = Some(v),
            Event::Gain(v) => self.gain = Some(v),
            Event::Hearing(v) => self.hearing = Some(v),
            Event::Game(v) => self.game = Some(v),
            Event::Dual(v) => self.dual = Some(v),
            Event::Codec(v) => self.codec = Some(v),
            Event::Find(v) => self.find = Some(v),
            Event::TouchSwitch(v) => self.touch = Some(v),
            Event::TouchKeys(k) => k.into_iter().for_each(|x| put_key(&mut self.touch_keys, x)),
            Event::TapSwitch(v) => self.tap = Some(v),
            Event::TapKeys(k) => k.into_iter().for_each(|x| put_key(&mut self.tap_keys, x)),
            Event::English(v) => self.english = Some(v),
            Event::InEar(v) => self.in_ear = Some(v),
            Event::Ding(v) => self.ding = Some(v),
            Event::AncCycle(v) => self.cycle = Some(v),
            Event::Spatial(v) => self.spatial = Some(v),
            Event::SpatialScene(v) => self.scene = Some(v),
            Event::SpatialSwitch(v) => self.spatial_switch = Some(v),
            Event::HeadControl(v) => self.head_control = Some(v),
            Event::EarAdaptive(v) => self.ear_adaptive = Some(v),
            Event::DynamicEq(v) => self.dynamic_eq = Some(v),
            Event::HideSearch(v) => self.hide_search = Some(v),
            Event::ProMicActivated(v) => self.pro_mic_active = Some(v),
            Event::ProMic(v) => self.pro_mic = Some(v),
            Event::FitTest(v) => self.fit = Some(v),
            Event::Group { on, stereo } => {
                self.group.on = Some(on);
                self.group.stereo = stereo;
            }
            Event::GroupStatus { master, max, speakers } => {
                self.group.master = Some(master);
                self.group.max = max;
                self.group.speakers = speakers;
            }
            Event::GroupFound { done, speakers } => {
                for s in speakers {
                    match self.group.found.iter_mut().find(|f| f.0 == s.0) {
                        Some(f) => f.1 = s.1,
                        None => self.group.found.push(s),
                    }
                }
                self.group.searching = !done;
            }
            Event::TimeRequest | Event::Ack { .. } => {}
            Event::Mic(e) => self.apply_mic(e),
        }
    }

    fn apply_mic(&mut self, e: MicEvent) {
        let m = &mut self.mic;
        macro_rules! unit {
            ($t:expr) => {
                m.units[$t as usize]
            };
        }
        match e {
            MicEvent::Battery(b) => m.battery = b,
            MicEvent::Tx { tx, connected, external, signal } => {
                let u = &mut unit!(tx);
                u.connected = Some(connected);
                u.external = external;
                u.signal = signal;
            }
            MicEvent::Mute(t, v) => unit!(t).mute = Some(v),
            MicEvent::Record(t, v) => unit!(t).record = Some(v),
            MicEvent::CardJob { tx, action, result, detail } => {
                unit!(tx).job = (action >= 2 && result == 0).then_some((action, detail));
            }
            MicEvent::Noise(t, v) => unit!(t).noise = Some(v),
            MicEvent::Gain(t, v) => unit!(t).gain = Some(v),
            MicEvent::Tone(t, v) => unit!(t).tone = Some(v),
            MicEvent::Channel(v) => m.channel = Some(v),
            MicEvent::AutoOff(t, v) => unit!(t).auto_off = Some(v),
            MicEvent::Led(t, v) => unit!(t).led = Some(v),
            MicEvent::LoopRecord(t, v) => unit!(t).loop_record = Some(v),
            MicEvent::AutoRecord(t, v) => unit!(t).auto_record = Some(v),
            MicEvent::PhoneSpeaker(v) => m.phone_speaker = Some(v),
            MicEvent::CameraPower(v) => m.camera_power = Some(v),
            MicEvent::Float32(t, v) => unit!(t).float32 = Some(v),
            MicEvent::Remote(t, v) => unit!(t).remote = Some(v),
            MicEvent::Timecode(t) => m.timecode = Some(t),
            MicEvent::Cards(c) => {
                m.units[1].card = Some(c[0]);
                m.units[2].card = Some(c[1]);
            }
            MicEvent::Meter(a, b) => m.meter = Some((a, b)),
        }
    }

    /// Reports that would follow a command the device accepts. Used to update the
    /// screen right away, and by the sample device.
    pub fn expected(cmd: &Cmd, model: &Model) -> Vec<Event> {
        let coupled = model.codecs.contains(&Codec::Multi);
        match cmd.clone() {
            Cmd::Noise(m) => vec![Event::Noise(m)],
            Cmd::Payload(p) if p.first() == Some(&9) => match p.get(1) {
                Some(4) => vec![Event::Noise(NoiseMode::Wind)],
                _ => vec![],
            },
            Cmd::AncLevel(v) => vec![Event::AncLevel(v)],
            Cmd::TransLevel(v) => vec![Event::TransLevel(v)],
            Cmd::Eq(v) => vec![Event::Eq(v)],
            Cmd::Bass(v) => vec![Event::Bass(v), Event::Eq(eq::BASS)],
            Cmd::CustomEq(v) => vec![Event::Eq(eq::CUSTOM), Event::CustomEq(v)],
            Cmd::Gain(v) => vec![Event::Gain(v)],
            Cmd::Hearing(v) => vec![Event::Hearing(v)],
            Cmd::Game(v) => vec![Event::Game(v)],
            Cmd::Dual(v) if coupled => {
                vec![Event::Dual(v), Event::Codec(if v { Codec::Multi } else { Codec::AacSbc })]
            }
            Cmd::Dual(v) => vec![Event::Dual(v)],
            Cmd::Codec(c) if coupled => vec![Event::Codec(c), Event::Dual(c == Codec::Multi)],
            Cmd::Codec(c) => vec![Event::Codec(c)],
            Cmd::Find(v) => vec![Event::Find(v)],
            Cmd::TouchSwitch(v) => vec![Event::TouchSwitch(v)],
            Cmd::TouchKey { side, key, value } => vec![Event::TouchKeys(vec![(side, key, value)])],
            Cmd::TapSwitch(v) => vec![Event::TapSwitch(v)],
            Cmd::TapKey { side, key, value } => vec![Event::TapKeys(vec![(side, key, value)])],
            Cmd::English(v) => vec![Event::English(v)],
            Cmd::InEar(v) => vec![Event::InEar(v)],
            Cmd::Ding(v) => vec![Event::Ding(v)],
            Cmd::AncCycle(v) => vec![Event::AncCycle(v)],
            Cmd::Spatial(v) => vec![Event::Spatial(v)],
            Cmd::SpatialScene(v) => vec![Event::SpatialScene(v)],
            Cmd::SpatialSwitch(v) => vec![Event::SpatialSwitch(v)],
            Cmd::HeadControl(v) => vec![Event::HeadControl(v)],
            Cmd::EarAdaptive(v) => vec![Event::EarAdaptive(v)],
            Cmd::DynamicEq(v) => vec![Event::DynamicEq(v)],
            Cmd::HideSearch(v) => vec![Event::HideSearch(v)],
            Cmd::ProMicActivate(v) => vec![Event::ProMicActivated(v)],
            Cmd::ProMic(v) => vec![Event::ProMic(v)],
            Cmd::Group { on, stereo } => vec![Event::Group { on, stereo }],
            Cmd::Mic(c) => Self::expected_mic(c).into_iter().map(Event::Mic).collect(),
            Cmd::Refresh
            | Cmd::PollBattery
            | Cmd::Payload(_)
            | Cmd::FitTest
            | Cmd::GroupScan
            | Cmd::GroupMembers(_)
            | Cmd::SyncTime => vec![],
        }
    }

    fn expected_mic(c: MicCmd) -> Option<MicEvent> {
        Some(match c {
            MicCmd::Mute(t, v) => MicEvent::Mute(t, v),
            MicCmd::Record(t, v) => MicEvent::Record(t, v),
            MicCmd::Noise(t, v) => MicEvent::Noise(t, v),
            MicCmd::Gain(t, v) => MicEvent::Gain(t, v),
            MicCmd::Tone(t, v) => MicEvent::Tone(t, v),
            MicCmd::Channel(v) => MicEvent::Channel(v),
            MicCmd::AutoOff(t, v) => MicEvent::AutoOff(t, v),
            MicCmd::Led(t, v) => MicEvent::Led(t, v),
            MicCmd::LoopRecord(t, v) => MicEvent::LoopRecord(t, v),
            MicCmd::AutoRecord(t, v) => MicEvent::AutoRecord(t, v),
            MicCmd::PhoneSpeaker(v) => MicEvent::PhoneSpeaker(v),
            MicCmd::CameraPower(v) => MicEvent::CameraPower(v),
            MicCmd::Float32(t, v) => MicEvent::Float32(t, v),
            MicCmd::Remote(t, v) => MicEvent::Remote(t, v),
            MicCmd::Timecode(t) => MicEvent::Timecode(t),
            MicCmd::FormatCard(_)
            | MicCmd::CheckCard(_)
            | MicCmd::CameraSync
            | MicCmd::Meter(_)
            | MicCmd::CardTime => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::by_id;

    #[test]
    fn rising_case_level_means_charging() {
        let t0 = Instant::now();
        let at = |s: u64| t0 + Duration::from_secs(s);
        let mut c = CaseTrend::default();
        assert!(!c.reading(50, at(0)));
        assert!(!c.reading(51, at(30)), "one step may be rounding");
        assert!(c.reading(52, at(60)));
        assert!(c.reading(52, at(300)));
        assert!(!c.reading(52, at(361)), "no rise for a while");
        assert!(c.reading(53, at(400)));
        assert!(!c.reading(52, at(410)), "falling");
        assert!(!c.reading(53, at(420)));
        assert!(c.reading(54, at(430)));

        // Shown only while an earphone is in the case.
        let mut s = State { has_case: true, ..State::default() };
        let cell = |p, charging| Some(Cell { percent: Some(p), charging });
        for p in [60, 63] {
            s.apply(&Event::Battery { left: cell(80, true), right: None, case: cell(p, false) });
        }
        assert!(s.case.unwrap().charging && !s.case_old);
        s.apply(&Event::Battery { left: cell(80, false), right: None, case: cell(63, false) });
        assert!(s.case_old);
    }

    #[test]
    fn keys_and_versions() {
        let mut s = State::default();
        s.apply(&Event::TouchKeys(vec![(0, 1, 3), (1, 2, 4)]));
        s.apply(&Event::TouchKeys(vec![(0, 1, 7)]));
        assert_eq!(key_value(&s.touch_keys, 0, 1), Some(7));
        assert_eq!(key_value(&s.touch_keys, 1, 2), Some(4));
        assert_eq!(key_value(&s.touch_keys, 1, 1), None);
        assert!(s.at_least(0) && !s.at_least(154));
        s.apply(&Event::Firmware("160".into()));
        assert!(s.at_least(154) && !s.at_least(161));
    }

    #[test]
    fn case_level_needs_an_earphone_inside() {
        let c = |p, charging| Some(Cell { percent: Some(p), charging });
        let mut s = State { has_case: true, ..Default::default() };
        // What a CERAMICS-MK2 reports while both earphones are worn.
        s.apply(&Event::Battery { left: c(85, false), right: c(85, false), case: c(1, false) });
        assert_eq!((s.left, s.case), (c(85, false), None));
        s.apply(&Event::Battery { left: c(85, true), right: c(80, false), case: c(60, false) });
        assert_eq!((s.case, s.case_old), (c(60, false), false));
        s.apply(&Event::Battery { left: c(85, false), right: c(0, false), case: c(1, false) });
        assert_eq!((s.right, s.case, s.case_old), (None, c(60, false), true));
    }

    #[test]
    fn dual_device_is_tied_to_the_codec_on_older_models() {
        let old = by_id("CERAMICS_X").unwrap();
        assert_eq!(
            State::expected(&Cmd::Codec(Codec::Ldac), old),
            [Event::Codec(Codec::Ldac), Event::Dual(false)]
        );
        let new = by_id("CERAMICS_MK2").unwrap();
        assert_eq!(State::expected(&Cmd::Dual(true), new), [Event::Dual(true)]);
    }
}
