//! The connection popup: inside the app, and as a window of its own while the app is closed
//! or minimised.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, TryRecvError};
use std::sync::{Arc, Mutex};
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
const STAY: f32 = 5.0;
const OUT: f32 = 0.26;
/// How long it stays once the levels have arrived or the pointer has left.
const READ: f32 = 4.0;
/// How long a pointer that no longer moves keeps it.
const REST: f32 = 3.0;
const HEIGHT: f32 = 340.0;
/// Room around the popup window for its shadow.
const ROOM: f32 = 34.0;

fn seconds(s: f32) -> Duration {
    Duration::from_secs_f32(s)
}

/// When the popup comes, stays and leaves. The two movements advance by what is drawn, not
/// by the clock, so a late frame never skips them; the time in between is real time.
pub struct Show {
    last: Instant,
    /// Time spent coming in, in seconds.
    pub age: f32,
    until: Instant,
    /// Time spent leaving.
    leaving: Option<f32>,
    /// Where the pointer was, and when it last moved.
    pointer: Option<(Pos2, Option<Instant>)>,
}

impl Show {
    pub fn new(now: Instant) -> Show {
        Show { last: now, age: 0.0, until: now + seconds(STAY), leaving: None, pointer: None }
    }

    /// Stays for at least this long from now.
    fn keep(&mut self, now: Instant, s: f32) {
        self.until = self.until.max(now + seconds(s));
    }

    pub fn leave(&mut self) {
        self.leaving.get_or_insert(0.0);
    }

    /// Call once before every frame. False when it is over and must not be drawn again.
    pub fn tick(&mut self, now: Instant) -> bool {
        let gap = now.saturating_duration_since(self.last).as_secs_f32();
        self.last = now;
        let step = gap.min(1.0 / 30.0);
        self.age += step;
        if let Some(t) = &mut self.leaving {
            *t += step;
        } else if now >= self.until {
            self.leaving = Some(0.0);
        }
        // Nothing was drawn for long: the window was minimised, or the PC slept.
        gap < 2.0 && self.leaving.is_none_or(|t| t < OUT)
    }

    /// Stays while the pointer moves on it. One that only happens to rest there does not count.
    pub fn hover(&mut self, now: Instant, pointer: Option<Pos2>, over: bool) {
        self.pointer = pointer.map(|p| match self.pointer {
            Some((q, moved)) if q.distance(p) < 1.0 => (q, moved),
            Some(_) => (p, Some(now)),
            None => (p, None),
        });
        let moved = self.pointer.and_then(|(_, moved)| moved);
        if over && moved.is_some_and(|m| now.saturating_duration_since(m) < seconds(REST)) {
            self.keep(now, READ);
        }
    }

    /// How far it has come in and how visible it is.
    /// Comes in with a small overshoot, leaves straight.
    pub fn motion(&self) -> (f32, f32) {
        let t = (self.age / 0.42).min(1.0) - 1.0;
        let (rise, fade) = (1.0 + 2.2 * t * t * t + 1.2 * t * t, (self.age / 0.2).min(1.0));
        let left = 1.0 - (self.leaving.unwrap_or(0.0) / OUT).min(1.0);
        (rise * left * left, fade * left)
    }

    /// When to draw the next frame.
    pub fn next_frame(&self, now: Instant) -> Duration {
        if self.age < 1.0 || self.leaving.is_some() {
            return Duration::from_millis(12);
        }
        self.until.saturating_duration_since(now).clamp(Duration::from_millis(12), Duration::from_millis(100))
    }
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
fn read(model: &'static Model, saved: &Saved, mut state: State, end: Instant) -> Option<State> {
    let scan = ScanHandle::start(Arc::new(|| {}));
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
    // Without a serial channel the device has to be heard advertising first.
    let end = Instant::now() + Duration::from_secs(if model.spp { 8 } else { 12 });
    std::thread::spawn(move || {
        let _ = tx.send(read(model, &saved, state, end));
    });
    window(cfg, card, Some((rx, end)))
}

/// `RoseRS --card TEXT`: shows the popup with values that are known already.
pub fn run_card(json: &str) -> eframe::Result<()> {
    let Some(_only) = system::lock("Popup") else { return Ok(()) };
    match serde_json::from_str(json) {
        Ok(card) => window(Config::load(), card, None),
        Err(_) => Ok(()),
    }
}

/// Brings the battery levels, and until when to wait for them.
type News = (Receiver<Option<State>>, Instant);

/// What the window and its guard tell each other.
#[derive(Default)]
struct Shared {
    /// When the last frame was drawn.
    beat: Mutex<Option<Instant>>,
    /// The device has gone, or the app shows its own popup.
    leave: AtomicBool,
}

/// Watches over the popup window from its own thread: tells it when the device has gone, and
/// ends the process when the window is no longer drawn (minimised, hidden, or stuck).
fn guard(shared: Arc<Shared>, key: String, reading: bool) {
    let start = Instant::now();
    let (mut seen, mut missed) = (false, 0);
    // Looking up the devices can take long, and must not hold up the other check.
    let s = shared.clone();
    std::thread::spawn(move || loop {
        if crate::link::active_devices().into_iter().any(|m| mac_text(m) == key) {
            (seen, missed) = (true, 0);
        } else {
            missed += 1;
        }
        if (seen && missed >= 2) || (reading && system::app_is_open()) {
            s.leave.store(true, Ordering::Relaxed);
        }
        std::thread::sleep(Duration::from_millis(400));
    });
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(250));
        let beat = *shared.beat.lock().unwrap_or_else(|e| e.into_inner());
        let (since, limit) = beat.map_or((start, 20), |b| (b, 2));
        if since.elapsed() > Duration::from_secs(limit) {
            std::process::exit(0);
        }
    });
}

struct Window {
    cfg: Config,
    model: &'static Model,
    card: Card,
    state: State,
    /// Set at the first frame that is on the screen.
    show: Option<Show>,
    placed: bool,
    closed: bool,
    /// Set while the device is still being read.
    news: Option<News>,
    /// When the levels arrived.
    filled: Option<Instant>,
    shared: Arc<Shared>,
}

fn window(cfg: Config, card: Card, news: Option<News>) -> eframe::Result<()> {
    let Some(model) = by_id(&card.model) else { return Ok(()) };
    let state = card.state(model);
    crate::pictures::set_chosen(&cfg.colors);
    let shared = Arc::new(Shared::default());
    guard(shared.clone(), card.key.clone(), news.is_some());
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
            Ok(Box::new(Window {
                cfg,
                model,
                card,
                state,
                show: None,
                placed: false,
                closed: false,
                news,
                filled: None,
                shared,
            }))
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
        // Nothing more is drawn; if the window does not go now, the guard ends the process.
        if self.closed {
            return;
        }
        let now = Instant::now();
        *self.shared.beat.lock().unwrap_or_else(|e| e.into_inner()) = Some(now);
        let show = self.show.get_or_insert_with(|| Show::new(now));
        if let Some((rx, end)) = &self.news {
            match rx.try_recv() {
                Ok(Some(s)) => {
                    self.state = s;
                    self.filled = Some(now);
                    self.news = None;
                    show.keep(now, READ);
                }
                Err(TryRecvError::Empty) if now < *end => show.keep(now, 0.5),
                _ => self.news = None,
            }
        }
        if self.shared.leave.load(Ordering::Relaxed) {
            show.leave();
        }
        if !show.tick(now) {
            self.closed = true;
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        let (rise, fade) = show.motion();
        let cells = cells(self.model, &self.state);
        let fill = self.filled.map_or(show.age, |t| t.elapsed().as_secs_f32());
        let mut close = false;
        let r = egui::Area::new(egui::Id::new("popup"))
            .fixed_pos(Pos2::new(ROOM, ROOM + 26.0 * (1.0 - rise)))
            .show(ctx, |ui| {
                ui.set_opacity(fade);
                close = body(ui, p, self.model, &self.card.key, &self.card.name, &cells, fill);
            })
            .response;
        // The place on the screen: a window that appears under a resting pointer is told
        // that the pointer moved.
        let pointer = system::pointer().map(Pos2::from).or_else(|| ctx.input(|i| i.pointer.latest_pos()));
        show.hover(now, pointer, r.contains_pointer());
        if close {
            show.leave();
        }
        let wait = if fill < 1.0 { Duration::from_millis(12) } else { show.next_frame(now) };
        ctx.request_repaint_after(wait.min(Duration::from_millis(if self.news.is_some() { 40 } else { 100 })));
    }
}

/// Added devices that are connected now, by address.
fn connected(cfg: &Config, active: &[u64]) -> BTreeSet<String> {
    let known = cfg.devices.iter().filter_map(|d| d.bt_mac);
    known.filter(|m| active.contains(m)).map(mac_text).collect()
}

/// Devices that count as connected, with how often in a row each was missing since. A short
/// gap, as when a link is set up or the list can't be read, is no new connection.
#[derive(Default)]
struct Known(Option<BTreeMap<String, u8>>);

impl Known {
    /// Checks in a row, half a second apart, after which a device has really gone.
    const GONE: u8 = 5;

    /// Takes the devices connected now; returns the new ones.
    fn update(&mut self, now: &BTreeSet<String>) -> Vec<String> {
        // What was connected already at the start is not news.
        let first = self.0.is_none();
        let known = self.0.get_or_insert_with(BTreeMap::new);
        known.retain(|k, missed| {
            *missed = if now.contains(k) { 0 } else { *missed + 1 };
            *missed < Self::GONE
        });
        let new = now.iter().filter(|k| known.insert((*k).clone(), 0).is_none()).cloned().collect();
        if first { Vec::new() } else { new }
    }
}

/// `RoseRS --watch`: waits without a window until an added device connects. Starts with
/// Windows and ends by itself once the setting is off.
pub fn watch() {
    let Some(_only) = system::lock("Watch") else { return };
    system::autostart(true);
    let mut known = Known::default();
    let (mut cfg, mut stamp) = (Config::load(), Config::stamp());
    loop {
        let new_stamp = Config::stamp();
        if new_stamp != stamp {
            (cfg, stamp) = (Config::load(), new_stamp);
        }
        if !cfg.watches() {
            return system::autostart(false);
        }
        let new = known.update(&connected(&cfg, &crate::link::active_devices()));
        // The open app shows the popup itself, and a game is not disturbed.
        if let Some(new) = new.first().filter(|_| !system::app_is_open() && !system::fullscreen()) {
            system::start_self(&["--popup", new]);
        }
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

    /// Plays a popup with a frame every `step` ms; returns when it ended and every visibility.
    fn play(step: u64, mut each: impl FnMut(&mut Show, Instant, f32)) -> (f32, Vec<f32>) {
        let t0 = Instant::now();
        let (mut show, mut seen) = (Show::new(t0), Vec::new());
        for i in 1..20_000 {
            let now = t0 + Duration::from_millis(step * i);
            let at = (now - t0).as_secs_f32();
            if !show.tick(now) {
                return (at, seen);
            }
            seen.push(show.motion().1);
            each(&mut show, now, at);
        }
        panic!("never closed");
    }

    #[test]
    fn closes_by_itself_and_never_without_its_animation() {
        for step in [4, 16, 50, 200, 900] {
            let (end, seen) = play(step, |_, _, _| {});
            assert!(end >= STAY && end < STAY + 8.0 * step as f32 / 1000.0 + OUT + 1.0, "{step}: {end}");
            let fading = seen.iter().rev().take_while(|f| **f < 1.0).count();
            assert!(fading >= 6, "{step}: {fading}");
        }
        // Closed at once by its cross while still coming in.
        let (end, seen) = play(16, |s, _, _| s.leave());
        assert!(end < 0.4 && seen.len() > 10);
    }

    #[test]
    fn a_resting_pointer_does_not_hold_it() {
        let at = |x| Some(Pos2::new(x, 5.0));
        assert!(play(16, |s, now, _| s.hover(now, at(5.0), true)).0 < 5.5);
        // Moving on it for 8 s holds it, resting afterwards only for a while.
        let (end, _) = play(16, |s, now, t| s.hover(now, at(t.min(8.0) * 100.0), true));
        assert!(end > 11.0 && end < 16.0, "{end}");
        // Moving somewhere else does not.
        assert!(play(16, |s, now, t| s.hover(now, at(t * 100.0), false)).0 < 5.5);
    }

    #[test]
    fn a_window_not_drawn_for_long_is_over() {
        let t0 = Instant::now();
        let mut show = Show::new(t0);
        assert!(show.tick(t0 + Duration::from_millis(16)));
        assert!(!show.tick(t0 + Duration::from_secs(30)));
    }

    #[test]
    fn a_short_gap_is_no_new_connection() {
        let set = |x: &[&str]| x.iter().map(|s| s.to_string()).collect::<BTreeSet<_>>();
        let mut k = Known::default();
        assert!(k.update(&set(&["a"])).is_empty());
        assert_eq!(k.update(&set(&["a", "b"])), ["b"]);
        for _ in 0..4 {
            assert!(k.update(&set(&[])).is_empty());
        }
        assert!(k.update(&set(&["a", "b"])).is_empty());
        for _ in 0..5 {
            k.update(&set(&["a"]));
        }
        assert_eq!(k.update(&set(&["a", "b"])), ["b"]);
    }
}
