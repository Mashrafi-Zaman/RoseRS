//! Current protocol: `FF seq {len type value..}* sum AA`, answers start with `DD`.

use super::*;

pub fn frame(seq: u8, payload: &[u8]) -> Vec<u8> {
    let mut f = vec![0xFF, seq, payload.len() as u8];
    f.extend_from_slice(payload);
    f.push(sum(&f));
    f.push(0xAA);
    f
}

pub fn eq_code(idx: u8) -> u8 {
    match idx {
        eq::POP => 1,
        eq::HIFI => 0,
        other => other,
    }
}

pub fn codec_code(c: Codec) -> u8 {
    match c {
        Codec::AacSbc => 0,
        Codec::Ldac => 1,
        Codec::Lhdc => 2,
        Codec::Lc3 => 3,
        Codec::Aptx => 4,
        Codec::AptxHd => 5,
        Codec::AptxAdaptive => 6,
        Codec::LdacLhdc | Codec::Multi => 0,
    }
}

fn codec_from(b: u8) -> Option<Codec> {
    Some(match b {
        0 => Codec::AacSbc,
        1 => Codec::Ldac,
        2 => Codec::Lhdc,
        3 => Codec::Lc3,
        4 => Codec::Aptx,
        5 => Codec::AptxHd,
        6 => Codec::AptxAdaptive,
        _ => return None,
    })
}

pub fn noise_code(m: NoiseMode) -> u8 {
    match m {
        NoiseMode::Anc => 1,
        NoiseMode::Normal => 2,
        NoiseMode::Trans => 3,
        NoiseMode::Wind => 4,
        NoiseMode::Adaptive => 5,
        NoiseMode::Extreme => 6,
        NoiseMode::AdaptiveDynamic => 7,
    }
}

pub fn noise_from(b: u8) -> Option<NoiseMode> {
    Some(match b {
        1 => NoiseMode::Anc,
        2 => NoiseMode::Normal,
        3 => NoiseMode::Trans,
        4 => NoiseMode::Wind,
        5 => NoiseMode::Adaptive,
        6 => NoiseMode::Extreme,
        7 => NoiseMode::AdaptiveDynamic,
        _ => return None,
    })
}

pub fn payloads(cmd: &Cmd, model: &Model, now: Clock) -> Vec<Vec<u8>> {
    let b = |v: bool| v as u8;
    let one = |p: &[u8]| vec![p.to_vec()];
    match cmd {
        Cmd::Refresh => {
            let mut q = vec![0xFA];
            q.extend_from_slice(&model.query);
            let mut out = vec![q];
            match model.id.as_str() {
                "ASTROX" => out.push(time(now)),
                "EARFEEL_IE2" => out.push(vec![0xFA, 0x29]),
                _ => {}
            }
            if model.eq.as_ref().is_some_and(|e| e.custom) {
                out.push(vec![0xFA, 0x3E]);
            }
            if model.group {
                out.push(vec![0xFA, 0x4A]);
                out.push(vec![0xFA, 0x4E]);
            }
            out
        }
        Cmd::PollBattery => one(&[0xFA, 0x0C]),
        Cmd::Noise(m) => one(&[0x09, noise_code(*m)]),
        Cmd::Payload(p) => one(p),
        Cmd::AncLevel(v) => one(&[0x2C, *v]),
        Cmd::TransLevel(v) => one(&[0x2D, *v]),
        Cmd::Eq(i) => one(&[0x2A, eq_code(*i)]),
        Cmd::Bass(v) => one(&[0x2A, 5, *v]),
        Cmd::CustomEq(v) => {
            let mut p = vec![0x3E];
            p.extend(v.iter().map(|x| eq_byte(*x)));
            vec![vec![0x2A, 4], p]
        }
        Cmd::Gain(v) => one(&[0x45, *v]),
        Cmd::Hearing(v) => one(&[0x46, *v]),
        Cmd::Game(v) => one(&[0x0E, b(*v)]),
        Cmd::Dual(v) => one(&[0x32, b(*v)]),
        Cmd::Codec(c) => one(&[0x2B, codec_code(*c)]),
        Cmd::Find(t) => one(&[0x2F, match t {
            FindTarget::Left => 1,
            FindTarget::Right => 2,
            FindTarget::Both => 3,
            FindTarget::Off => 4,
        }]),
        Cmd::TouchSwitch(v) => one(&[0x07, b(!*v)]),
        Cmd::TouchKey { side, key, value } => one(&[0x01, side << 4 | key, *value]),
        Cmd::TapSwitch(v) => one(&[0x3B, b(*v)]),
        Cmd::TapKey { side, key, value } => one(&[0x3C, side << 4 | key, *value]),
        Cmd::English(v) => one(&[0x31, b(*v)]),
        Cmd::InEar(v) => one(&[0x08, b(!*v)]),
        Cmd::Ding(v) => one(&[0x2E, *v]),
        Cmd::AncCycle(c) => one(&[0x36, b(c.anc), b(c.wind), b(c.normal), b(c.trans)]),
        Cmd::Spatial(v) => one(&[0x38, *v]),
        Cmd::SpatialScene(v) => one(&[0x3D, *v]),
        Cmd::SpatialSwitch(v) => one(&[0x33, b(*v)]),
        Cmd::HeadControl(v) => one(&[0x39, b(*v)]),
        Cmd::EarAdaptive(v) => one(&[0x3A, b(*v)]),
        Cmd::DynamicEq(v) => one(&[0x29, b(*v)]),
        Cmd::HideSearch(_) => Vec::new(),
        Cmd::ProMicActivate(v) => one(&[0x49, 0, b(*v)]),
        Cmd::ProMic(v) => one(&[0x49, 1, b(*v)]),
        Cmd::FitTest => one(&[0xFA, 0x47]),
        Cmd::Group { on, stereo } => one(&[0x4A, b(*on), b(*stereo)]),
        Cmd::GroupScan => one(&[0x4B, 0]),
        Cmd::GroupMembers(m) => {
            let mut p = vec![0x4E, m.len() as u8];
            for x in m {
                p.push(x.channel);
                p.extend_from_slice(&x.mac);
            }
            vec![p]
        }
        Cmd::SyncTime => vec![time(now)],
        Cmd::Mic(_) => Vec::new(),
    }
}

fn time(c: Clock) -> Vec<u8> {
    vec![0x35, (c.year / 100) as u8, (c.year % 100) as u8, c.month, c.day, c.hour, c.minute, c.second]
}

pub fn take(b: &[u8]) -> Take {
    let Some(start) = b.iter().position(|&x| x == 0xDD || x == 0xFF) else {
        return Take::Skip(b.len());
    };
    if start > 0 {
        return Take::Skip(start);
    }
    let mut p = 2;
    loop {
        match (b.get(p), b.get(p + 1)) {
            (Some(&c), Some(0xAA)) if p > 2 && checksum_ok(&b[..p], c) => return Take::Frame(p + 2),
            (Some(0), Some(_)) => return Take::Skip(1),
            (Some(&len), Some(_)) => p += 1 + len as usize,
            _ => return Take::Need,
        }
    }
}

/// Some firmware leaves the header byte out of the sum.
fn checksum_ok(body: &[u8], c: u8) -> bool {
    sum(body) == c || sum(&body[1..]) == c
}

pub fn parse(f: &[u8], model: &Model, out: &mut Vec<Event>) {
    if f[0] != 0xDD {
        return; // our own command echoed back
    }
    let seq = f[1];
    let mut p = 2;
    while p < f.len() - 2 {
        let len = f[p] as usize;
        let body = &f[p + 1..(p + 1 + len).min(f.len() - 2)];
        if let Some((&t, v)) = body.split_first() {
            value(seq, t, v, model, out);
        }
        p += 1 + len;
    }
}

fn value(seq: u8, t: u8, v: &[u8], model: &Model, out: &mut Vec<Event>) {
    if model.mic && mic::parse(t, v, out) {
        return;
    }
    let Some(&a) = v.first() else { return };
    let on = a == 1;
    let ev = match t {
        0xFE => {
            let code = if v.len() >= 2 { u16::from_be_bytes([v[0], v[1]]) } else { a as u16 };
            Event::Ack { seq, result: Ack::from_code(code) }
        }
        0x01 => Event::TouchKeys(key_pairs(v)),
        0x3C => Event::TapKeys(key_pairs(v)),
        0x07 => Event::TouchSwitch(a == 0),
        0x08 => Event::InEar(a == 0),
        0x09 => match noise_from(a) {
            Some(m) => Event::Noise(m),
            None => return,
        },
        0x0C => Event::Battery {
            left: cell(a),
            right: v.get(1).and_then(|x| cell(*x)),
            case: v.get(2).and_then(|x| cell(*x)),
        },
        0x0D => Event::Firmware(version_digits(v)),
        0x3F => Event::DongleFirmware(version_digits(v)),
        0x0E => Event::Game(on),
        0x29 => Event::DynamicEq(on),
        0x2A => {
            if a == eq::BASS {
                out.push(Event::Bass(v.get(1).copied().unwrap_or(0)));
            }
            Event::Eq(eq_code(a))
        }
        0x2B => match codec_from(a) {
            Some(c) => Event::Codec(c),
            None => return,
        },
        0x2C => Event::AncLevel(a),
        0x2D => Event::TransLevel(a),
        0x2E => Event::Ding(a),
        0x2F => Event::Find(match a {
            1 => FindTarget::Left,
            2 => FindTarget::Right,
            3 => FindTarget::Both,
            _ => FindTarget::Off,
        }),
        0x31 => Event::English(on),
        0x32 => Event::Dual(on),
        0x33 => Event::SpatialSwitch(on),
        0x35 => Event::TimeRequest,
        0x36 if v.len() >= 4 => Event::AncCycle(Cycle {
            anc: a == 1,
            wind: v[1] == 1,
            normal: v[2] == 1,
            trans: v[3] == 1,
        }),
        0x38 => Event::Spatial(a),
        0x39 => Event::HeadControl(on),
        0x3A => Event::EarAdaptive(on),
        0x3B => Event::TapSwitch(on),
        0x3D => Event::SpatialScene(a),
        0x3E => match eq_values(v) {
            Some(e) => Event::CustomEq(e),
            None => return,
        },
        0x45 => Event::Gain(a),
        0x46 => Event::Hearing(a),
        0x47 => Event::FitTest(on),
        0x49 => {
            out.push(Event::ProMicActivated(on));
            Event::ProMic(v.get(1) == Some(&1))
        }
        0x4A => Event::Group { on, stereo: v.get(1) == Some(&1) },
        0x4B if v.len() >= 3 => Event::GroupFound {
            done: v[1] == 1,
            speakers: v[3..].chunks_exact(7).map(|c| (mac6(&c[1..]), c[0] as i8)).collect(),
        },
        0x4E if v.len() >= 3 => Event::GroupStatus {
            master: a == 0,
            max: v[1],
            speakers: v[3..]
                .chunks_exact(8)
                .map(|c| GroupSpeaker { state: c[0], channel: c[1], mac: mac6(&c[2..]) })
                .collect(),
        },
        _ => return,
    };
    out.push(ev);
}

fn mac6(b: &[u8]) -> [u8; 6] {
    b[..6].try_into().unwrap()
}
