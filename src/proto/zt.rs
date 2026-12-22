//! Protocol of EarFeel i5, HeadFeel and EarFree i3: `08 EE 00 00 00 group item len 00 value.. sum`.

use super::*;

fn frame(g: u8, i: u8, v: &[u8]) -> Vec<u8> {
    let mut f = vec![0x08, 0xEE, 0, 0, 0, g, i, 10 + v.len() as u8, 0];
    f.extend_from_slice(v);
    f.push(sum(&f));
    f
}

fn level_code(p: Proto, v: u8) -> u8 {
    match (p, v) {
        (Proto::Zt229, 1) => 0,
        (Proto::Zt229, 3) => 1,
        (Proto::Zt229, 5) => 2,
        (_, 3) => 2,
        (_, 5) => 3,
        (_, o) => o,
    }
}

fn level_from(b: u8) -> u8 {
    match b {
        0 => 1,
        1 => 3,
        _ => 5,
    }
}

pub fn frames(cmd: &Cmd, model: &Model) -> Vec<Vec<u8>> {
    let p = model.proto;
    let b = |v: bool| v as u8;
    let one = |g: u8, i: u8, v: &[u8]| vec![frame(g, i, v)];
    match cmd {
        Cmd::Refresh => {
            let list: &[(u8, u8)] = match p {
                Proto::Zt231 => &[
                    (1, 1), (6, 2), (2, 1), (6, 3), (8, 1), (0x0D, 1), (4, 1), (6, 5), (6, 7), (0x0E, 6),
                    (2, 2), (2, 3), (1, 3), (8, 2),
                ],
                Proto::Zt229 => &[
                    (1, 1), (6, 2), (2, 1), (6, 3), (8, 1), (0x0D, 1), (4, 1), (0x0A, 1), (6, 5), (0x0C, 1),
                    (6, 7), (6, 4), (0x0E, 3),
                ],
                _ => &[(1, 1), (6, 2), (2, 1), (6, 3), (8, 1), (0x0D, 1), (4, 1), (0x0A, 1), (0x0C, 1)],
            };
            let mut out: Vec<Vec<u8>> = list.iter().map(|(g, i)| frame(*g, *i, &[])).collect();
            if model.hide_search {
                // The original sends this one with a shorter header.
                out.push(vec![0x08, 0xEE, 0, 0, 0x0B, 1, 0x0A, 0, 0x0C]);
            }
            out
        }
        Cmd::PollBattery if p == Proto::Zt231 => one(1, 3, &[]),
        Cmd::PollBattery => one(1, 1, &[]),
        Cmd::Noise(m) => {
            if *m == NoiseMode::Adaptive {
                return one(6, 0x82, &[2, 0, 0, 0]);
            }
            if p == Proto::Zt219 {
                let v: &[u8] = match m {
                    NoiseMode::Anc => &[1, 0, 0],
                    NoiseMode::Trans => &[0, 1, 0],
                    NoiseMode::Normal | NoiseMode::Wind => &[0, 0, 1],
                    _ => return Vec::new(),
                };
                return one(6, 0x82, v);
            }
            let v: &[u8] = match m {
                NoiseMode::Anc => &[1, 0, 0, 0],
                NoiseMode::Normal => &[0, 1, 0, 0],
                NoiseMode::Wind => &[0, 0, 1, 0],
                NoiseMode::Trans => &[0, 0, 0, 1],
                _ => return Vec::new(),
            };
            one(6, 0x82, v)
        }
        Cmd::AncLevel(v) => one(6, 0x87, &[level_code(p, *v)]),
        Cmd::TransLevel(v) => one(6, 0x84, &[level_code(p, *v)]),
        Cmd::Eq(i) => match *i {
            eq::POP | eq::HIFI | eq::ROCK | eq::LIGHT => one(2, 0x81, &[*i]),
            eq::CUSTOM if p == Proto::Zt231 => one(2, 0x81, &[3]),
            _ => Vec::new(),
        },
        Cmd::CustomEq(v) if p == Proto::Zt231 => {
            let e: Vec<u8> = v.iter().map(|x| eq_byte(*x)).collect();
            vec![frame(2, 0x81, &[3]), frame(2, 0x82, &e)]
        }
        Cmd::Gain(v) if p == Proto::Zt231 => one(2, 0x83, &[v + 1]),
        Cmd::Game(v) => one(6, 0x83, &[b(!*v)]),
        Cmd::Dual(v) if p == Proto::Zt231 => one(8, 0x82, &[b(*v)]),
        Cmd::Dual(v) => one(8, 0x81, &[b(!*v)]),
        Cmd::Codec(c) => match (p, c) {
            (_, Codec::AacSbc) => one(8, 0x81, &[0]),
            (_, Codec::Ldac) => one(8, 0x81, &[1]),
            (Proto::Zt231, Codec::Lhdc) => one(8, 0x81, &[2]),
            (Proto::Zt231, Codec::LdacLhdc) => one(8, 0x81, &[3]),
            _ => Vec::new(),
        },
        Cmd::Find(t) => {
            let v: [u8; 2] = match t {
                FindTarget::Off => [3, 0],
                FindTarget::Right => [1, 1],
                _ => [0, 1],
            };
            let item = match (p, t) {
                (Proto::Zt229, _) | (Proto::Zt219, FindTarget::Off) => 0x82,
                _ => 2,
            };
            one(0x0E, item, &v)
        }
        Cmd::TouchSwitch(v) => one(0x0A, 0x81, &[b(!*v)]),
        Cmd::TouchKey { side, key, value } if *side < 2 && (1..=4).contains(key) => {
            one(4, 0x81, &[*side, key - 1, *value])
        }
        Cmd::English(v) if p == Proto::Zt231 => one(0x0D, 0x81, &[b(*v)]),
        Cmd::InEar(v) => one(0x0C, 0x81, &[b(!*v)]),
        Cmd::Ding(v) => match (p, *v) {
            (_, 0) => Vec::new(),
            (Proto::Zt229, v) => one(0x0E, 0x83, &[v - 1]),
            (_, v) => one(0x0E, 3, &[v]),
        },
        Cmd::AncCycle(c) => one(6, 0x85, &[b(c.normal), b(c.trans), b(c.wind), b(c.anc)]),
        Cmd::HideSearch(v) if p == Proto::Zt219 => one(0x0B, 0x81, &[b(*v)]),
        _ => Vec::new(),
    }
}

pub fn take(b: &[u8]) -> Take {
    let Some(start) = b.windows(2).position(|w| w == [0x08, 0xEE]) else {
        // Keep a trailing 08: the rest of the header may still arrive.
        let keep = usize::from(b.last() == Some(&0x08));
        return if b.len() > keep { Take::Skip(b.len() - keep) } else { Take::Need };
    };
    if start > 0 {
        return Take::Skip(start);
    }
    if b.len() < 8 {
        return Take::Need;
    }
    let n = b[7] as usize;
    if n < 10 {
        return Take::Skip(2);
    }
    if b.len() < n {
        return Take::Need;
    }
    if sum(&b[..n - 1]) == b[n - 1] {
        Take::Frame(n)
    } else {
        Take::Skip(2)
    }
}

pub fn parse(f: &[u8], p: Proto, out: &mut Vec<Event>) {
    let v = &f[9..f.len() - 1];
    let Some(&a) = v.first() else { return };
    let group = (f[5], f[6] & 0x7F);
    let ev = match group {
        (1, 1) if v.len() >= 7 => {
            let c = |x: u8, chg: u8| {
                Some(Cell { percent: (x <= 100).then_some(x), charging: chg != 0 && x <= 100 })
            };
            Event::Battery { left: c(v[2], v[4]), right: c(v[3], v[5]), case: c(v[6], 0) }
        }
        (1, 3) => Event::Battery { left: None, right: None, case: cell(a) },
        (0x0D, 1) => Event::Firmware(version_digits(&v[..v.len().min(3)])),
        (2, 1) => Event::Eq(if p == Proto::Zt231 && a == 3 { eq::CUSTOM } else { a }),
        (2, 2) => match eq_values(v) {
            Some(e) => Event::CustomEq(e),
            None => return,
        },
        (2, 3) => Event::Gain(a.saturating_sub(1)),
        (4, 1) if v.len() >= 8 => Event::TouchKeys(
            v[..8].iter().enumerate().map(|(i, x)| (i as u8 / 4, i as u8 % 4 + 1, *x)).collect(),
        ),
        (6, 2) => match noise(v, p) {
            Some(m) => Event::Noise(m),
            None => return,
        },
        (6, 3) => Event::Game(a == 0),
        (6, 4) => Event::TransLevel(level_from(a)),
        (6, 5) if v.len() >= 4 => Event::AncCycle(Cycle {
            normal: a == 1,
            trans: v[1] == 1,
            wind: v[2] == 1,
            anc: v[3] == 1,
        }),
        (6, 7) => {
            if p == Proto::Zt231 {
                if let Some(t) = v.get(1) {
                    out.push(Event::TransLevel(level_from(*t)));
                }
            }
            Event::AncLevel(level_from(a))
        }
        (8, 1) => {
            if p != Proto::Zt231 {
                out.push(Event::Dual(a == 0));
            }
            Event::Codec(match a {
                0 => Codec::AacSbc,
                1 => Codec::Ldac,
                2 => Codec::Lhdc,
                3 => Codec::LdacLhdc,
                _ => return,
            })
        }
        (8, 2) => Event::Dual(a == 1),
        (0x0A, 1) => Event::TouchSwitch(a == 0),
        (0x0B, 1) => Event::HideSearch(a == 0),
        (0x0C, 1) => Event::InEar(a == 0),
        (0x0E, 2) => Event::Find(match v {
            [_, 0, ..] => FindTarget::Off,
            [1, ..] => FindTarget::Right,
            _ => FindTarget::Left,
        }),
        (0x0E, 3) => Event::Ding(a + 1),
        (0x0E, 6) => Event::Ding(a),
        _ => return,
    };
    out.push(ev);
}

fn noise(v: &[u8], p: Proto) -> Option<NoiseMode> {
    let i = v.iter().position(|x| *x != 0)?;
    if i == 0 && v[0] == 2 {
        return Some(NoiseMode::Adaptive);
    }
    let order: &[NoiseMode] = if p == Proto::Zt219 {
        &[NoiseMode::Anc, NoiseMode::Trans, NoiseMode::Normal]
    } else {
        &[NoiseMode::Anc, NoiseMode::Normal, NoiseMode::Wind, NoiseMode::Trans]
    };
    order.get(i).copied()
}
