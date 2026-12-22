//! Protocol of the first CERAMICS, AGATE and EXPLORER models.
//! Commands: `00 op 01 00 len value..`, answers: `00 27 01 00 len type n value..`.

use super::*;

fn set(op: u8, v: &[u8]) -> Vec<Vec<u8>> {
    let mut f = vec![0, op, 1, 0, v.len() as u8];
    f.extend_from_slice(v);
    vec![f]
}

/// Interface levels are 1 light, 3 moderate, 5 deep; the wire counts down from deep.
fn level_code(v: u8) -> u8 {
    match v {
        5 => 0,
        3 => 1,
        1 => 2,
        o => o,
    }
}

fn level_from(b: u8) -> u8 {
    match b {
        0 => 5,
        1 => 3,
        2 => 1,
        o => o,
    }
}

pub fn frames(cmd: &Cmd, model: &Model) -> Vec<Vec<u8>> {
    let b = |v: bool| v as u8;
    match cmd {
        Cmd::Refresh => {
            let mut types = vec![0x01, 0x0C, 0x04, 0x08, 0x0B, 0x02, 0x05, 0x09, 0x13, 0x11, 0x16];
            if model.proto == Proto::Explorer {
                types.extend([0x12, 0x0A]);
            } else if model.language {
                types.push(0x0A);
            }
            types
                .into_iter()
                .map(|t| vec![if t == 5 { 2 } else { 0 }, 0x27, 1, 0, 1, t])
                .collect()
        }
        Cmd::PollBattery => vec![vec![0, 0x27, 1, 0, 1, 1]],
        Cmd::Noise(m) => match m {
            NoiseMode::Wind => set(0x2C, &[0]),
            NoiseMode::Anc => set(0x2C, &[1]),
            NoiseMode::Trans => set(0x2C, &[2]),
            NoiseMode::Normal => set(0x2C, &[if model.proto == Proto::Explorer { 0 } else { 3 }]),
            _ => Vec::new(),
        },
        Cmd::AncLevel(v) => set(0x30, &[level_code(*v)]),
        Cmd::TransLevel(v) => set(0x31, &[level_code(*v)]),
        Cmd::Eq(i) => match *i {
            eq::HIFI => set(0x20, &[0, 0]),
            eq::POP => set(0x20, &[0, 1]),
            eq::ROCK => set(0x20, &[0, 2]),
            _ => Vec::new(),
        },
        Cmd::Game(v) => set(0x25, &[b(*v)]),
        Cmd::Dual(v) => set(0x2B, &[if *v { 0 } else { 2 }]),
        Cmd::Codec(c) => match c {
            Codec::Multi => set(0x2B, &[0]),
            Codec::Ldac => set(0x2B, &[1]),
            Codec::AacSbc => set(0x2B, &[2]),
            Codec::Lhdc => set(0x2B, &[3]),
            _ => Vec::new(),
        },
        Cmd::Find(t) => set(0x2A, &[match t {
            FindTarget::Off => 0,
            FindTarget::Left => 1,
            FindTarget::Right => 2,
            FindTarget::Both => 3,
        }]),
        Cmd::TouchSwitch(v) => set(0x33, &[b(*v)]),
        // Keys are numbered L1 R1 L2 R2 L3 R3 L-long R-long.
        Cmd::TouchKey { side, key, value } if *side < 2 && (1..=4).contains(key) => {
            set(0x22, &[(key - 1) * 2 + side + 1, 1, *value])
        }
        Cmd::English(v) => set(0x29, &[b(*v)]),
        Cmd::InEar(v) => set(0x26, &[b(*v)]),
        Cmd::Ding(v) => set(0x32, &[*v]),
        _ => Vec::new(),
    }
}

pub fn take(b: &[u8]) -> Take {
    if b.len() < 5 {
        return Take::Need;
    }
    if !(b[1] == 0x27 || b[1] == 0x28) || b[2] != 1 || b[3] != 0 {
        return Take::Skip(1);
    }
    let n = 5 + b[4] as usize;
    if b.len() < n {
        Take::Need
    } else {
        Take::Frame(n)
    }
}

pub fn parse(f: &[u8], out: &mut Vec<Event>) {
    let Some(&t) = f.get(5) else { return };
    let v = f.get(7..).unwrap_or(&[]);
    let Some(&a) = v.first() else { return };
    let ev = match t {
        0x01 => Event::Battery {
            left: cell(a),
            right: v.get(1).and_then(|x| cell(*x)),
            case: v.get(2).and_then(|x| cell(*x)),
        },
        0x02 if v.len() >= 4 => Event::Firmware(u16::from_be_bytes([v[2], v[3]]).to_string()),
        0x04 => Event::Eq(match v.last() {
            Some(0) => eq::HIFI,
            Some(1) => eq::POP,
            Some(2) => eq::ROCK,
            _ => return,
        }),
        0x05 => Event::TouchKeys(
            v.iter().take(8).enumerate().map(|(i, x)| (i as u8 % 2, i as u8 / 2 + 1, *x)).collect(),
        ),
        0x08 => Event::Game(a == 1),
        0x09 => Event::InEar(a == 1),
        0x0A => Event::English(a == 1),
        0x0B => {
            out.push(Event::Dual(a == 0));
            Event::Codec(match a {
                0 => Codec::Multi,
                1 => Codec::Ldac,
                2 => Codec::AacSbc,
                3 => Codec::Lhdc,
                _ => return,
            })
        }
        0x0C => Event::Noise(match a {
            0 => NoiseMode::Wind,
            1 => NoiseMode::Anc,
            2 => NoiseMode::Trans,
            _ => NoiseMode::Normal,
        }),
        0x11 => Event::AncLevel(level_from(a)),
        0x12 => Event::TransLevel(level_from(a)),
        0x13 => Event::Ding(a),
        0x16 => Event::TouchSwitch(a == 1),
        _ => return,
    };
    out.push(ev);
}
