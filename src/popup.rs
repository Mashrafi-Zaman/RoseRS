//! The connection popup: inside the app, and as a window of its own while the app is closed
//! or minimised.

use std::collections::BTreeSet;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, vec2, Color32, Pos2, Rect, Rounding, Sense, Stroke, Ui, Vec2, ViewportCommand};
use serde::{Deserialize, Serialize};

use crate::config::{Config, Saved};
use crate::link::{mac_text, Link, Msg, ScanHandle, Target};
use crate::model::{by_id, Kind, Model, Slot};
use crate::pages::device::cells;
use crate::pictures::View;
use crate::proto::{Cell, Event, MicEvent};
use crate::state::State;
use crate::system;
use crate::ui::art::{self, Art};
use crate::ui::kit::{battery_ring, close_button, text_in, Battery};
use crate::ui::*;

/// How long it stays, and how long leaving takes, in seconds.
pub const STAY: f32 = 5.0;
pub const OUT: f32 = 0.22;
const HEIGHT: f32 = 340.0;
/// Room around the popup window for its shadow.
const ROOM: f32 = 34.0;

/// How far it has come in and how visible it is, `age` seconds after it appeared.
/// Comes in with a small overshoot, leaves straight.
pub fn motion(age: f32) -> (f32, f32) {
    if age > STAY - OUT {
        let t = ((STAY - age) / OUT).clamp(0.0, 1.0);
        (t * t, t)
    } else {
        let t = (age / 0.42).min(1.0) - 1.0;
        (1.0 + 2.2 * t * t * t + 1.2 * t * t, (age / 0.2).min(1.0))
    }
}

/// When to draw the next frame.
pub fn next_frame(age: f32) -> Duration {
    let moving = age < 1.0 || age > STAY - OUT;
    Duration::from_secs_f32(if moving { 0.012 } else { (STAY - OUT - age).clamp(0.012, 0.2) })
}

fn width(n: usize) -> f32 {
    (104.0 * n as f32).max(332.0)
}

/// Draws the popup itself. True when its cross was clicked.
/// `age` is how long the levels have been there, in seconds.
pub fn body(ui: &mut Ui, p: Palette, model: &Model, key: &str, name: &str, cells: &[Battery], age: f32) -> bool {
    let w = width(cells.len());
    let mut close = false;
    egui::Frame::none()
        .fill(p.surface_container)
        .stroke(Stroke::new(1.0_f32, color_lerp(p.outline_variant, p.primary, 0.35)))
        .rounding(Rounding::same(28.0))
        .shadow(egui::epaint::Shadow {
            offset: vec2(0.0, 10.0),
            blur: 30.0,
            spread: 0.0,
            color: Color32::from_black_alpha(if p.is_dark { 150 } else { 60 }),
        })
        .inner_margin(egui::Margin { left: 20.0, right: 20.0, top: 14.0, bottom: 18.0 })
        .show(ui, |ui| {
            ui.set_width(w);
            ui.spacing_mut().item_spacing.y = 0.0;
            let (pic, _) = ui.allocate_exact_size(vec2(w, 150.0), Sense::hover());
            art::device(ui.painter(), Art::Device(model, key, View::Whole), pic, p);
            let x = Rect::from_center_size(pic.right_top() + vec2(-10.0, 14.0), Vec2::splat(30.0));
            close = close_button(ui, x, "close popup");
            let (line, _) = ui.allocate_exact_size(vec2(w, 26.0), Sense::hover());
            text_in(ui, line, name, font_bold(19.0), p.on_surface);
            ui.add_space(2.0);
            let (line, _) = ui.allocate_exact_size(vec2(w, 18.0), Sense::hover());
            let g = ui.painter().layout_no_wrap("Connected".into(), font_medium(12.4), p.success);
            let left = line.center().x - (g.size().x + 14.0) / 2.0;
            ui.painter().circle_filled(Pos2::new(left + 4.0, line.center().y), 4.0, p.success);
            ui.painter().galley(Pos2::new(left + 14.0, line.center().y - g.size().y / 2.0), g, p.success);
            ui.add_space(14.0);
            let (row, _) = ui.allocate_exact_size(vec2(w, 98.0), Sense::hover());
            ui.painter().rect_filled(
                row,
                Rounding::same(20.0),
                color_lerp(p.surface_container, p.surface_container_high, 0.6),
            );
            let step = w / cells.len().max(1) as f32;
            for (i, cell) in cells.iter().enumerate() {
                let r = Rect::from_min_size(row.min + vec2(step * i as f32, 0.0), vec2(step, row.height()));
                if i > 0 {
                    ui.painter().vline(
                        r.left(),
                        (r.top() + 26.0)..=(r.bottom() - 26.0),
                        Stroke::new(1.0_f32, p.outline_variant),
                    );
                }
                // The rings fill while the popup arrives.
                battery_ring(ui, r, cell, ((age - 0.15) / 0.7).clamp(0.0, 1.0));
            }
        });
    close
}

/// Everything the popup window shows; passed to it as text.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Card {
    model: String,
    key: String,
    name: String,
    cells: [Option<(u8, bool)>; 3],
    old: bool,
    mic: [Option<(u8, bool)>; 4],
}

impl Card {
    pub fn new(model: &Model, key: &str, name: &str, s: &State) -> Card {
        let level = |c: Option<Cell>| c.and_then(|c| Some((c.percent?, c.charging)));
        Card {
            model: model.id.clone(),
            key: key.into(),
            name: name.into(),
            cells: [s.left, s.right, s.case].map(level),
            old: s.case_old,
            mic: s.mic.battery.map(level),
        }
    }

    fn state(&self, m: &Model) -> State {
        let cell = |c: Option<(u8, bool)>| c.map(|(p, charging)| Cell { percent: Some(p), charging });
        let [left, right, case] = self.cells.map(cell);
        let mut s = State { left, right, case, case_old: self.old, has_case: has_case(m), ..State::default() };
        s.mic.battery = self.mic.map(cell);
        s
    }

    /// Shows this in a window of its own, from another process.
    pub fn show(&self) {
        if let Ok(json) = serde_json::to_string(self) {
            system::start_self(&["--card", &json]);
        }
    }
}

pub fn has_case(m: &Model) -> bool {
    m.kind == Kind::Tws && m.battery.contains(&Slot::C)
}

/// What is known before the device has answered.
fn before(cfg: &Config, model: &Model, key: &str) -> State {
    State {
        has_case: has_case(model),
        case: cfg.cases.get(key).map(|p| Cell { percent: Some(*p), charging: false }),
        case_old: cfg.cases.contains_key(key),
        ..State::default()
    }
}

/// Reads the battery of a device that has just connected, then lets go of it.
fn read(model: &'static Model, saved: &Saved, mut state: State) -> Option<State> {
    let scan = ScanHandle::start(Arc::new(|| {}));
    let end = Instant::now() + Duration::from_secs(12);
    // Right after connecting the device may not answer yet.
    'again: while Instant::now() < end {
        let target = Target { model, bt_mac: saved.bt_mac, ble_mac: saved.ble_mac, paired: true };
        let link = Link::open(target, scan.clone(), Arc::new(|| {}));
        loop {
            // The app connects by itself; two at once would get in each other's way.
            if system::app_is_open() {
                return None;
            }
            match link.rx.recv_timeout(Duration::from_millis(100)) {
                Ok(Msg::Event(ev)) => {
                    state.apply(&ev);
                    if matches!(ev, Event::Battery { .. } | Event::Mic(MicEvent::Battery(_))) {
                        keep_case_level(&saved.key(), &state);
                        return Some(state);
                    }
                }
                Ok(Msg::Closed(_)) | Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) if Instant::now() > end => break 'again,
                _ => {}
            }
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    None
}

/// Keeps the last known case level current while the app is closed.
fn keep_case_level(key: &str, s: &State) {
    let Some(p) = s.case.and_then(|c| c.percent).filter(|_| s.has_case && !s.case_old) else { return };
    let mut cfg = Config::load();
    if !system::app_is_open() {
        cfg.cases.insert(key.into(), p);
        cfg.case_times.insert(key.into(), crate::link::clock().text());
        cfg.save();
    }
}

/// `RoseRS --popup ADDRESS`: shows the popup at once and fills in the battery when the
/// device has answered.
pub fn run(address: &str) -> eframe::Result<()> {
    let Some(_only) = system::lock("Popup") else { return Ok(()) };
    let cfg = Config::load();
    let Some(saved) = cfg.devices.iter().find(|d| d.key() == address).cloned() else { return Ok(()) };
    let Some(model) = by_id(&saved.model) else { return Ok(()) };
    let state = before(&cfg, model, address);
    let card = Card::new(model, address, cfg.names.get(address).unwrap_or(&saved.name), &state);
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let _ = tx.send(read(model, &saved, state));
    });
    window(cfg, card, Some(rx))
}

/// `RoseRS --card TEXT`: shows the popup with values that are known already.
pub fn run_card(json: &str) -> eframe::Result<()> {
    let Some(_only) = system::lock("Popup") else { return Ok(()) };
    match serde_json::from_str(json) {
        Ok(card) => window(Config::load(), card, None),
        Err(_) => Ok(()),
    }
}

struct Window {
    cfg: Config,
    model: &'static Model,
    card: Card,
    state: State,
    /// Set at the first frame that is on the screen.
    since: Option<Instant>,
    placed: bool,
    /// Brings the battery levels while the device is still being read.
    news: Option<Receiver<Option<State>>>,
    /// When the levels arrived.
    filled: Option<Instant>,
}

fn window(cfg: Config, card: Card, news: Option<Receiver<Option<State>>>) -> eframe::Result<()> {
    let Some(model) = by_id(&card.model) else { return Ok(()) };
    let state = card.state(model);
    crate::pictures::set_chosen(&cfg.colors);
    let size = vec2(width(cells(model, &state).len()) + 40.0 + 2.0 * ROOM, HEIGHT + 2.0 * ROOM);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            // Not the app's title, which is how the app finds its own window.
            .with_title("RoseRS popup")
            .with_inner_size(size)
            .with_resizable(false)
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_taskbar(false)
            .with_active(false)
            .with_icon(egui::IconData { rgba: crate::ICON.to_vec(), width: 128, height: 128 }),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "RoseRS popup",
        options,
        Box::new(move |cc| {
            install_fonts(&cc.egui_ctx);
            Ok(Box::new(Window { cfg, model, card, state, since: None, placed: false, news, filled: None }))
        }),
    )
}

impl eframe::App for Window {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }

    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let p = sync_theme(ctx, self.cfg.theme_mode);
        if !std::mem::replace(&mut self.placed, true) {
            // In the middle at the bottom, as inside the app.
            if let Some([middle, bottom]) = system::work_area_bottom() {
                let edge = Pos2::new(middle, bottom) / ctx.pixels_per_point();
                let size = ctx.screen_rect().size();
                let at = edge - vec2(size.x / 2.0, size.y - ROOM + 14.0);
                ctx.send_viewport_cmd(ViewportCommand::OuterPosition(at));
            }
            ctx.request_repaint();
            return;
        }
        let second_ago = || Instant::now().checked_sub(Duration::from_secs(1));
        let mut age = self.since.get_or_insert_with(Instant::now).elapsed().as_secs_f32();
        if let Some(rx) = &self.news {
            let got = rx.try_recv();
            if let Ok(Some(s)) = &got {
                self.state = s.clone();
                self.filled = Some(Instant::now());
            }
            if !matches!(got, Err(TryRecvError::Empty)) {
                self.news = None;
                // The app was opened meanwhile and shows its own.
                if !matches!(got, Ok(Some(_))) && system::app_is_open() {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                    return;
                }
            }
            // Waits for the levels, then stays long enough to read them.
            if age > 1.0 {
                self.since = second_ago();
                age = 1.0;
            }
        }
        if age > STAY {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        let (rise, fade) = motion(age);
        let cells = cells(self.model, &self.state);
        let fill = self.filled.map_or(age, |t| t.elapsed().as_secs_f32());
        let mut close = false;
        let r = egui::Area::new(egui::Id::new("popup"))
            .fixed_pos(Pos2::new(ROOM, ROOM + 26.0 * (1.0 - rise)))
            .show(ctx, |ui| {
                ui.set_opacity(fade);
                close = body(ui, p, self.model, &self.card.key, &self.card.name, &cells, fill);
            })
            .response;
        // Stays while the pointer is on it.
        if r.contains_pointer() && age > 1.0 && age < STAY - OUT {
            self.since = second_ago();
        }
        if close {
            self.news = None;
            self.since = Instant::now().checked_sub(Duration::from_secs_f32(STAY - OUT));
        }
        let wait = if fill < 1.0 {
            Duration::from_millis(12)
        } else if self.news.is_some() {
            Duration::from_millis(40)
        } else {
            next_frame(age)
        };
        ctx.request_repaint_after(wait);
    }
}

/// Added devices that are connected now, by address.
fn connected(cfg: &Config, active: &[u64]) -> BTreeSet<String> {
    let known = cfg.devices.iter().filter_map(|d| d.bt_mac);
    known.filter(|m| active.contains(m)).map(mac_text).collect()
}

/// `RoseRS --watch`: waits without a window until an added device connects. Starts with
/// Windows and ends by itself once the setting is off.
pub fn watch() {
    let Some(_only) = system::lock("Watch") else { return };
    system::autostart(true);
    let mut before: Option<BTreeSet<String>> = None;
    let (mut cfg, mut stamp) = (Config::load(), Config::stamp());
    loop {
        let new_stamp = Config::stamp();
        if new_stamp != stamp {
            (cfg, stamp) = (Config::load(), new_stamp);
        }
        if !cfg.watches() {
            return system::autostart(false);
        }
        let now = connected(&cfg, &crate::link::active_devices());
        // What was connected already at the start is not news.
        if let Some(b) = &before {
            // The open app shows the popup itself, and a game is not disturbed.
            if let Some(new) = now.difference(b).next() {
                if !system::app_is_open() && !system::fullscreen() {
                    system::start_self(&["--popup", new]);
                }
            }
        }
        before = Some(now);
        std::thread::sleep(Duration::from_millis(500));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_survives_the_trip() {
        let m = by_id("CERAMICS_MK2").unwrap();
        let c = |p, charging| Some(Cell { percent: Some(p), charging });
        let s = State { left: c(80, true), right: None, case: c(55, false), case_old: true, has_case: true, ..State::default() };
        let card = Card::new(m, "41:42", "Mine \"1\"", &s);
        let back: Card = serde_json::from_str(&serde_json::to_string(&card).unwrap()).unwrap();
        assert_eq!(back, card);
        let shown = cells(m, &back.state(m));
        assert_eq!(shown.iter().map(|b| (b.percent, b.charging, b.old)).collect::<Vec<_>>(),
            [(Some(80), true, false), (None, false, false), (Some(55), false, true)]);
    }

    #[test]
    fn only_added_devices_count() {
        let mut cfg = Config::default();
        cfg.remember(&Saved { model: "MOKA".into(), name: "A".into(), bt_mac: Some(5), ble_mac: None });
        assert!(connected(&cfg, &[6]).is_empty());
        assert_eq!(connected(&cfg, &[6, 5]).len(), 1);
    }
}
