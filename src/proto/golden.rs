//! Checks every command against the bytes the vendor's own app produces,
//! and the parsers against reports it understands.

use std::collections::BTreeMap;

use super::*;
use crate::model::{by_id, models};

const NOW: Clock = Clock { year: 2026, month: 12, day: 23, hour: 1, minute: 4, second: 45 };

type Golden = BTreeMap<String, BTreeMap<String, Vec<Option<Vec<u8>>>>>;

/// The command behind one of the vendor's function names, for argument `a`.
fn command(name: &str, a: u8) -> Option<Cmd> {
    use Cmd::*;
    let level = matches!(a, 1 | 3 | 5);
    let key = |side, key| (a < 9).then_some(TouchKey { side, key, value: a });
    let tap = |side, key| (a < 9).then_some(TapKey { side, key, value: a });
    let c = match name {
        "setNoiseModeAnc" => Noise(NoiseMode::Anc),
        "setNoiseModeNormal" => Noise(NoiseMode::Normal),
        "setNoiseModeTrans" => Noise(NoiseMode::Trans),
        "setNoiseModeWind" => Noise(NoiseMode::Wind),
        "setAncAutoOn" => Noise(NoiseMode::Adaptive),
        "setAncAutoDynamicOn" => Noise(NoiseMode::AdaptiveDynamic),
        "setDeepAncOn" => Noise(NoiseMode::Extreme),
        "setAncLevel" if level => AncLevel(a),
        "setTransLevel" if level => TransLevel(a),
        "setAudioAacSbc" => Codec(crate::model::Codec::AacSbc),
        "setAudioLdac" => Codec(crate::model::Codec::Ldac),
        "setAudioLhdc" => Codec(crate::model::Codec::Lhdc),
        "setAudioLc3" => Codec(crate::model::Codec::Lc3),
        "setAudioAptx" => Codec(crate::model::Codec::Aptx),
        "setAudioAptxHd" => Codec(crate::model::Codec::AptxHd),
        "setAudioAptxAdaptive" => Codec(crate::model::Codec::AptxAdaptive),
        "setAudioLdacLhdc" => Codec(crate::model::Codec::LdacLhdc),
        "setConnectMulOn" | "setAudioMulDevice" => Dual(true),
        "setConnectMulOff" => Dual(false),
        "setDingLevel" if (1..=5).contains(&a) => Ding(a),
        "setDynamicEqOn" => DynamicEq(true),
        "setDynamicEqOff" => DynamicEq(false),
        "setEarAdaptiveOn" => EarAdaptive(true),
        "setEarAdaptiveOff" => EarAdaptive(false),
        "setEarDetectionOn" => InEar(true),
        "setEarDetectionOff" => InEar(false),
        "setEarLanguageChinese" => English(false),
        "setEarLanguageEnglish" => English(true),
        "setEarTipFitTest" => FitTest,
        "setEqBassPlus" if a < 5 => Bass(a),
        "setEqHifi" => Eq(eq::HIFI),
        "setEqPop" => Eq(eq::POP),
        "setEqRock" => Eq(eq::ROCK),
        "setEqLight" => Eq(eq::LIGHT),
        "setEqCustom" => Eq(eq::CUSTOM),
        "setEqEap" => Eq(6),
        "setEqGame1" => Eq(0xA0),
        "setEqGame2" => Eq(0xA1),
        "setEqGame3" => Eq(0xA2),
        "setEqGame4" => Eq(0xA3),
        "setEqGame5" => Eq(0xA4),
        "setFindDeviceBoth" => Find(FindTarget::Both),
        "setFindDeviceLeft" => Find(FindTarget::Left),
        "setFindDeviceRight" => Find(FindTarget::Right),
        "setFindOff" => Find(FindTarget::Off),
        "setGainLevel" if a < 3 => Gain(a),
        "setGameModeOn" => Game(true),
        "setGameModeOff" => Game(false),
        "setHeadMoveModeOn" => HeadControl(true),
        "setHeadMoveModeOff" => HeadControl(false),
        "setHearingProtection" if a < 7 => Hearing(a),
        "setHideSearchOn" => HideSearch(true),
        "setHideSearchOff" => HideSearch(false),
        "setIndependentMicModeActivateOn" => ProMicActivate(true),
        "setIndependentMicModeActivateOff" => ProMicActivate(false),
        "setIndependentMicModeOn" => ProMic(true),
        "setIndependentMicModeOff" => ProMic(false),
        "setLeftTouchOne" => return key(0, 1),
        "setLeftTouchTwo" => return key(0, 2),
        "setLeftTouchThree" => return key(0, 3),
        "setLeftTouchLong" => return key(0, 4),
        "setRightTouchOne" => return key(1, 1),
        "setRightTouchTwo" => return key(1, 2),
        "setRightTouchThree" => return key(1, 3),
        "setRightTouchLong" => return key(1, 4),
        "setLeftTapTwo" => return tap(0, 2),
        "setLeftTapThree" => return tap(0, 3),
        "setRightTapTwo" => return tap(1, 2),
        "setRightTapThree" => return tap(1, 3),
        "setSpatialAudioModeOff" => Spatial(0),
        "setSpatialAudioModeHead" => Spatial(1),
        "setSpatialAudioModeFixed" => Spatial(2),
        "setSpatialAudioMusicModeTV" => SpatialScene(0),
        "setSpatialAudioMusicModeMusic" => SpatialScene(1),
        "setSpatialAudioMusicModeMovie" => SpatialScene(2),
        "setSpatialAudioMusicModeGame" => SpatialScene(3),
        "setSpatialAudioSwitchOn" => SpatialSwitch(true),
        "setSpatialAudioSwitchOff" => SpatialSwitch(false),
        "setTapOn" => TapSwitch(true),
        "setTapOff" => TapSwitch(false),
        "setTime" => SyncTime,
        "setTouchOn" => TouchSwitch(true),
        "setTouchOff" => TouchSwitch(false),
        _ => return None,
    };
    Some(c)
}

#[test]
fn commands_match_the_original_app() {
    let golden: Golden =
        serde_json::from_str(include_str!("../../tests/data/golden_tx.json")).unwrap();
    let mut checked = 0;
    for (proto, functions) in &golden {
        let model = by_id(match proto.as_str() {
            "v2" => "RS_COMMON_V2",
            "v1" => "RS_COMMON",
            "f8" => "CERAMICS_X",
            "explorer" => "EXPLORER",
            "zt231" => "HEADFREE",
            "zt229" => "EARFREE_I5",
            "zt219" => "EARFREE_I3",
            p => panic!("{p}"),
        })
        .unwrap();
        let mut names = std::collections::BTreeSet::new();
        for (name, args) in functions {
            for (a, want) in args.iter().enumerate() {
                let (Some(want), Some(cmd)) = (want, command(name, a as u8)) else { continue };
                let mut wire = Wire::new(model);
                let got = wire.encode(&cmd, NOW);
                let last = got.last().unwrap_or_else(|| panic!("{proto} {name}({a}) sends nothing"));
                if proto == "v2" {
                    assert_eq!(&last[3..last.len() - 2], &want[..], "{proto} {name}({a})");
                } else {
                    assert_eq!(last, want, "{proto} {name}({a})");
                }
                names.insert(name.clone());
                checked += 1;
            }
        }
        let missed: Vec<_> = functions.keys().filter(|n| !names.contains(*n)).collect();
        assert!(missed.is_empty(), "{proto}: no command for {missed:?}");
    }
    assert!(checked > 900, "only {checked} commands compared");
}

fn hex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

fn v2_rx(tlv: &[&[u8]]) -> Vec<u8> {
    let mut f = vec![0xDD, 7];
    for t in tlv {
        f.push(t.len() as u8);
        f.extend_from_slice(t);
    }
    f.push(sum(&f));
    f.push(0xAA);
    f
}

fn c(p: u8, charging: bool) -> Option<Cell> {
    Some(Cell { percent: Some(p), charging })
}

#[test]
fn v2_framing() {
    let mut w = Wire::new(by_id("CERAMICS_MK2").unwrap());
    assert_eq!(w.encode(&Cmd::Noise(NoiseMode::Anc), NOW), [hex("ff000209010baa")]);
    assert_eq!(w.encode(&Cmd::Noise(NoiseMode::Anc), NOW), [hex("ff010209010caa")]);
    let f = v2_rx(&[&[0x0C, 90, 91, 0x7F], &[0x0D, 1, 6, 0], &[0x09, 2], &[0x2A, 0], &[0x32, 0]]);
    let want = [
        Event::Battery {
            left: c(90, false),
            right: c(91, false),
            case: Some(Cell { percent: None, charging: false }),
        },
        Event::Firmware("160".into()),
        Event::Noise(NoiseMode::Normal),
        Event::Eq(eq::HIFI),
        Event::Dual(false),
    ];
    assert_eq!(w.feed(&f), want);
    // Byte by byte, behind noise and an echo of our own frame.
    let mut got = Vec::new();
    let mut stream = vec![0x00, 0x13];
    stream.extend(hex("ff000209010baa"));
    stream.extend(&f);
    for b in stream {
        got.extend(w.feed(&[b]));
    }
    assert_eq!(got, want);
}

#[test]
fn v2_payload_bytes_that_look_like_a_frame_end() {
    let mut w = Wire::new(by_id("CERAMICS_MK2").unwrap());
    let f = v2_rx(&[&[0x3E, 0xAA, 0xAA, 1, 2, 3, 4, 5, 6, 0xAA, 0xAA], &[0x0E, 1]]);
    let ev = w.feed(&f);
    assert_eq!(ev.len(), 2);
    assert_eq!(ev[1], Event::Game(true));
}

#[test]
fn v2_reports() {
    let mut w = Wire::new(by_id("SPEAKFEEL2").unwrap());
    let mut one = |t: &[u8]| w.feed(&v2_rx(&[t]));
    assert_eq!(one(&[0x01, 1, 3, 0x14, 8]), [Event::TouchKeys(vec![(0, 1, 3), (1, 4, 8)])]);
    assert_eq!(one(&[0x2A, 5, 2]), [Event::Bass(2), Event::Eq(eq::BASS)]);
    assert_eq!(one(&[0x49, 1, 0]), [Event::ProMicActivated(true), Event::ProMic(false)]);
    assert_eq!(one(&[0xFE, 4]), [Event::Ack { seq: 7, result: Ack::Unsupported }]);
    assert_eq!(
        one(&[0x36, 1, 0, 1, 0]),
        [Event::AncCycle(Cycle { anc: true, wind: false, normal: true, trans: false })]
    );
    assert_eq!(
        one(&[0x3E, 1, 0x82, 3, 0x86, 0, 0, 0, 0, 0, 6]),
        [Event::CustomEq([1, -2, 3, -6, 0, 0, 0, 0, 0, 6])]
    );
    assert_eq!(
        one(&[0x4E, 0, 4, 1, 1, 2, 9, 8, 7, 6, 5, 4]),
        [Event::GroupStatus {
            master: true,
            max: 4,
            speakers: vec![GroupSpeaker { state: 1, channel: 2, mac: [9, 8, 7, 6, 5, 4] }],
        }]
    );
    assert_eq!(
        one(&[0x4B, 2, 1, 1, 0xC4, 9, 8, 7, 6, 5, 4]),
        [Event::GroupFound { done: true, speakers: vec![([9, 8, 7, 6, 5, 4], -60)] }]
    );
}

#[test]
fn v2_custom_eq_and_group_commands() {
    let mut w = Wire::new(by_id("CERAMICS_MK2").unwrap());
    let f = w.encode(&Cmd::CustomEq([6, -6, 0, 1, -1, 9, -9, 0, 0, 2]), NOW);
    assert_eq!(&f[0][3..5], [0x2A, 4]);
    assert_eq!(&f[1][3..14], [0x3E, 6, 0x86, 0, 1, 0x81, 6, 0x86, 0, 0, 2]);
    let g = w.encode(
        &Cmd::GroupMembers(vec![Member { channel: 1, mac: [1, 2, 3, 4, 5, 6] }]),
        NOW,
    );
    assert_eq!(&g[0][3..12], [0x4E, 1, 1, 1, 2, 3, 4, 5, 6]);
}

#[test]
fn v1_reports() {
    let mut w = Wire::new(by_id("CAMBRIAN").unwrap());
    assert_eq!(w.feed(&hex("dd000209 01aa".replace(' ', "").as_str())), [Event::Noise(NoiseMode::Anc)]);
    assert_eq!(
        w.feed(&hex("dd00022b04aadd00022a00aa")),
        [Event::Dual(true), Event::Codec(Codec::Multi), Event::Eq(eq::HIFI)]
    );
    assert_eq!(w.feed(&hex("dd00040d010203aa")), [Event::Firmware("123".into())]);
}

#[test]
fn f8_reports() {
    let mut w = Wire::new(by_id("CERAMICS_X").unwrap());
    assert_eq!(
        w.feed(&hex("00270100050103da5bff")),
        [Event::Battery {
            left: c(90, true),
            right: c(91, false),
            case: Some(Cell { percent: None, charging: false }),
        }]
    );
    assert_eq!(w.feed(&hex("0027010006020401060003")), [Event::Firmware("3".into())]);
    assert_eq!(w.feed(&hex("002701000404020002")), [Event::Eq(eq::ROCK)]);
    // Left 2 4 6, right 3 5 7.
    assert_eq!(
        w.feed(&hex("0227010009050102030405060708"))
            .into_iter()
            .map(|e| match e {
                Event::TouchKeys(k) => k,
                _ => panic!(),
            })
            .next()
            .unwrap(),
        [(0, 1, 2), (1, 1, 3), (0, 2, 4), (1, 2, 5), (0, 3, 6), (1, 3, 7), (0, 4, 8)]
    );
}

#[test]
fn zt_reports() {
    let mut w = Wire::new(by_id("EARFREE_I5").unwrap());
    assert_eq!(
        w.feed(&hex("08ee0000000101110000005a5b01006423")),
        [Event::Battery { left: c(90, true), right: c(91, false), case: c(100, false) }]
    );
    assert_eq!(w.feed(&hex("08ee0000000d010d0001060018")), [Event::Firmware("160".into())]);
    assert_eq!(w.feed(&hex("08ee00000006030b00000a")), [Event::Game(true)]);
    assert_eq!(w.feed(&hex("08ee00000006020e00000001000d")), [Event::Noise(NoiseMode::Wind)]);
    assert_eq!(w.feed(&hex("08ee00000006070b000210")), [Event::AncLevel(5)]);
    assert_eq!(w.feed(&hex("08ee0000000e030b000416")), [Event::Ding(5)]);
    let mut h = Wire::new(by_id("HEADFREE").unwrap());
    assert_eq!(
        h.feed(&hex("08ee00000006070c00020112")),
        [Event::TransLevel(3), Event::AncLevel(5)]
    );
    assert_eq!(
        h.feed(&hex("08ee00000001030b00585d")),
        [Event::Battery { left: None, right: None, case: c(88, false) }]
    );
    let mut i3 = Wire::new(by_id("EARFREE_I3").unwrap());
    assert_eq!(i3.feed(&hex("08ee00000006020d000001000c")), [Event::Noise(NoiseMode::Trans)]);
}

#[test]
fn microphone() {
    let mut w = Wire::new(by_id("AURAMIC").unwrap());
    assert_eq!(&w.encode(&Cmd::Mic(MicCmd::Gain(MicTarget::Tx1, 12)), NOW)[0][3..6], [0x55, 1, 12]);
    assert_eq!(
        &w.encode(&Cmd::Mic(MicCmd::Remote(MicTarget::Tx2, 1)), NOW)[0][3..7],
        [0x72, 2, 1, 1]
    );
    assert_eq!(
        w.feed(&v2_rx(&[&[0x51, 80, 0xDA, 0x7F, 1], &[0x5D, 1], &[0x54, 2, 3]])),
        [
            Event::Mic(MicEvent::Battery([
                c(80, false),
                c(90, true),
                Some(Cell { percent: None, charging: false }),
                c(1, false),
            ])),
            Event::Mic(MicEvent::Channel(1)),
            Event::Mic(MicEvent::Noise(MicTarget::Tx2, 3)),
        ]
    );
    assert_eq!(
        w.feed(&v2_rx(&[&[0x7A, 0, 60, 0, 120, 0xFF, 0xFF, 0xFF, 0xFF, 2, 0]])),
        [Event::Mic(MicEvent::Cards([
            Card { minutes: Some((60, 120)), health: 2 },
            Card { minutes: None, health: 0 },
        ]))]
    );
}

#[test]
fn every_model_can_do_what_it_lists() {
    for m in models().iter().filter(|m| m.supported()) {
        let mut w = Wire::new(m);
        let mut must = |cmd: Cmd| {
            assert!(!w.encode(&cmd, NOW).is_empty(), "{}: {cmd:?} sends nothing", m.id);
        };
        must(Cmd::Refresh);
        if let Some(n) = &m.noise {
            for x in &n.modes {
                must(Cmd::Noise(match x.as_str() {
                    "anc" => NoiseMode::Anc,
                    "wind" => NoiseMode::Wind,
                    "trans" => NoiseMode::Trans,
                    "normal" => NoiseMode::Normal,
                    o => panic!("{o}"),
                }));
            }
            n.anc.iter().for_each(|v| must(Cmd::AncLevel(*v)));
            n.trans.iter().for_each(|v| must(Cmd::TransLevel(*v)));
        }
        if let Some(e) = &m.eq {
            e.presets.iter().chain(&e.game).for_each(|p| must(Cmd::Eq(p.idx)));
            if e.custom {
                must(Cmd::CustomEq([0; 10]));
            }
        }
        m.codecs.iter().for_each(|c| must(Cmd::Codec(*c)));
        for s in m.touch.iter().flat_map(|t| &t.sides) {
            for k in &s.keys {
                must(Cmd::TouchKey { side: s.side, key: *k, value: 1 });
            }
        }
        for (have, cmd) in [
            (m.gain.is_some(), Cmd::Gain(1)),
            (m.hearing.is_some(), Cmd::Hearing(1)),
            (m.bass.is_some(), Cmd::Bass(1)),
            (m.ding.is_some(), Cmd::Ding(3)),
            (m.ding.as_ref().is_some_and(|d| d.off), Cmd::Ding(0)),
            (m.touch.as_ref().is_some_and(|t| t.switch), Cmd::TouchSwitch(true)),
            (m.tap.is_some(), Cmd::TapSwitch(true)),
            (m.game, Cmd::Game(true)),
            (m.dual, Cmd::Dual(true)),
            (m.find, Cmd::Find(FindTarget::Both)),
            (m.language, Cmd::English(true)),
            (m.in_ear, Cmd::InEar(true)),
            (m.anc_cycle, Cmd::AncCycle(Cycle::default())),
            (m.limit, Cmd::Noise(NoiseMode::Extreme)),
            (m.adaptive.is_some(), Cmd::Noise(NoiseMode::Adaptive)),
            (m.adaptive_dynamic.is_some(), Cmd::Noise(NoiseMode::AdaptiveDynamic)),
            (m.spatial, Cmd::Spatial(1)),
            (m.spatial_switch, Cmd::SpatialSwitch(true)),
            (m.ear_adaptive, Cmd::EarAdaptive(true)),
            (m.dynamic_eq, Cmd::DynamicEq(true)),
            (m.hide_search, Cmd::HideSearch(true)),
            (m.pro_mic, Cmd::ProMic(true)),
            (m.group, Cmd::GroupScan),
        ] {
            if have {
                must(cmd);
            }
        }
    }
}
