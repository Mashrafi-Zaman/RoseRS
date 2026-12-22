//! First common protocol: `FF 00 len payload AA`, answers `DD len len type value.. AA`.

use super::*;

fn frame(p: &[u8]) -> Vec<u8> {
    let mut f = vec![0xFF, 0, p.len() as u8];
    f.extend_from_slice(p);
    f.push(0xAA);
    f
}

pub fn frames(cmd: &Cmd, model: &Model) -> Vec<Vec<u8>> {
    let b = |v: bool| v as u8;
    let one = |p: &[u8]| vec![frame(p)];
    match cmd {
        Cmd::Refresh => {
            let mut out = one(&[
                0xFA, 0x01, 0x07, 0x08, 0x09, 0x0C, 0x0D, 0x0E, 0x12, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x33,
            ]);
            match model.id.as_str() {
                "BUDSFREE" => out.push(vec![
                    0xFF, 0x05, 0x08, 0xFA, 0x2A, 0x09, 0x0C, 0x0E, 0x07, 0x01, 0x2B, 0xAA,
                ]),
                "OPENFREE" => out.push(frame(&[0xFA, 0x2B])),
                "OPENLINK" => out.push(frame(&[0xFA, 0x45])),
                _ => {}
            }
            if model.language {
                out.push(frame(&[0xFA, 0x31]));
            }
            out
        }
        Cmd::PollBattery => one(&[0xFA, 0x0C]),
        Cmd::Noise(m) => match m {
            NoiseMode::Anc | NoiseMode::Normal | NoiseMode::Trans | NoiseMode::Wind => {
                one(&[0x09, super::v2::noise_code(*m)])
            }
            _ => Vec::new(),
        },
        Cmd::Payload(p) => one(p),
        Cmd::AncLevel(v) => one(&[0x2C, *v]),
        Cmd::TransLevel(v) => one(&[0x2D, *v]),
        Cmd::Eq(i) if *i <= eq::ROCK => one(&[0x2A, super::v2::eq_code(*i)]),
        Cmd::Gain(v) => one(&[0x45, *v]),
        Cmd::Game(v) => one(&[0x0E, b(*v)]),
        Cmd::Dual(v) => one(&[0x2B, if *v { 4 } else { 0 }]),
        Cmd::Codec(c) => match c {
            Codec::AacSbc | Codec::Ldac | Codec::Lhdc | Codec::Lc3 => {
                one(&[0x2B, super::v2::codec_code(*c)])
            }
            Codec::Multi => one(&[0x2B, 4]),
            _ => Vec::new(),
        },
        Cmd::Find(t) => one(&[0x2F, match t {
            FindTarget::Left => 1,
            FindTarget::Right => 2,
            FindTarget::Both => 3,
            FindTarget::Off => 4,
        }]),
        Cmd::TouchSwitch(v) => one(&[0x07, b(!*v)]),
        Cmd::TouchKey { side, key, value } => one(&[0x01, side << 4 | key, *value]),
        Cmd::English(v) => one(&[0x2F, b(*v)]),
        Cmd::InEar(v) => one(&[0x08, b(!*v)]),
        Cmd::Ding(v) => one(&[0x2E, *v]),
        Cmd::Spatial(v) => one(&[0x33, b(*v != 0)]),
        Cmd::SpatialSwitch(v) => one(&[0x33, b(*v)]),
        _ => Vec::new(),
    }
}

pub fn take(b: &[u8]) -> Take {
    let Some(start) = b.iter().position(|&x| x == 0xDD || x == 0xFF) else {
        return Take::Skip(b.len());
    };
    if start > 0 {
        return Take::Skip(start);
    }
    if b.len() < 3 {
        return Take::Need;
    }
    let n = 3 + u16::from_be_bytes([b[1], b[2]]) as usize;
    if n > 512 {
        return Take::Skip(1);
    }
    match b.get(n) {
        Some(0xAA) => Take::Frame(n + 1),
        Some(_) => Take::Skip(1),
        None => Take::Need,
    }
}

pub fn parse(f: &[u8], out: &mut Vec<Event>) {
    if f[0] != 0xDD || f.len() < 6 {
        return;
    }
    let (t, v) = (f[3], &f[4..f.len() - 1]);
    let a = v[0];
    let ev = match t {
        0x01 => Event::TouchKeys(key_pairs(v)),
        0x07 => Event::TouchSwitch(a == 0),
        0x08 => Event::InEar(a == 0),
        0x09 => match super::v2::noise_from(a) {
            Some(m) => Event::Noise(m),
            None => return,
        },
        0x0C => Event::Battery {
            left: cell(a),
            right: v.get(1).and_then(|x| cell(*x)),
            case: v.get(2).and_then(|x| cell(*x)),
        },
        0x0D => Event::Firmware(version_digits(v)),
        0x0E => Event::Game(a == 1),
        0x2A => Event::Eq(super::v2::eq_code(a)),
        // Value 4 is "two devices", which excludes the high-quality codecs.
        0x2B => {
            out.push(Event::Dual(a == 4));
            Event::Codec(match a {
                0 => Codec::AacSbc,
                1 => Codec::Ldac,
                2 => Codec::Lhdc,
                3 => Codec::Lc3,
                4 => Codec::Multi,
                _ => return,
            })
        }
        0x2C => Event::AncLevel(a),
        0x2D => Event::TransLevel(a),
        0x2E => Event::Ding(a),
        0x2F => Event::Find(match a {
            1 => FindTarget::Left,
            2 => FindTarget::Right,
            3 => FindTarget::Both,
            _ => FindTarget::Off,
        }),
        0x31 => Event::English(a == 1),
        0x32 => Event::Dual(a == 1),
        0x33 => Event::SpatialSwitch(a == 1),
        0x45 => Event::Gain(a),
        _ => return,
    };
    out.push(ev);
}
