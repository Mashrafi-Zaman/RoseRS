//! Window shell: navigation, header, connection handling, dialogs.

use std::cell::RefCell;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, vec2, Align, Align2, Color32, FontId, Layout, Pos2, Rect, Rounding, Sense, Stroke,
    TextureHandle, Vec2,
};

use crate::config::{Config, Saved};
use crate::link::{mac_text, Found, Link, Msg, ScanHandle, Target, Via, Waker};
use crate::model::{by_id, Kind, Model, Slot};
use crate::pages::{self, connect::Pane};
use crate::proto::{Ack, Cell, Cmd, Event, MicCmd, MicEvent};
use crate::state::State;
use crate::system::flash_window;
use crate::ui::icons::{self, Icon};
use crate::ui::kit::{badge, close_button};
use crate::ui::toast::{ToastKind, ToastManager};
use crate::ui::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Device,
    Sound,
    Controls,
    Settings,
}

/// Widest the pages get, in points.
const MAX_WIDTH: f32 = 1060.0;

/// A connection attempt or an open connection.
pub struct Conn {
    link: Link,
    pub model: &'static Model,
    pub name: String,
    pub saved: Saved,
    pub via: Option<Via>,
    pub state: State,
    /// A pretend device of a development build.
    sample: bool,
    /// Bluetooth address, the key for everything stored about the device.
    pub key: String,
    /// Its own Bluetooth name.
    own_name: String,
    /// The connection popup was shown.
    greeted: bool,
    /// The user asked for this connection, so a failure is explained.
    asked: bool,
    /// Sequence numbers of recent user commands, to match rejections.
    sent: Vec<u8>,
    warned: bool,
}

pub struct Dialog {
    pub title: String,
    pub body: String,
    pub confirm: &'static str,
    pub danger: bool,
    pub act: Vec<Act>,
}

impl Dialog {
    /// Only something to read.
    fn tell(title: String, body: String) -> Dialog {
        Dialog { title, body, confirm: "OK", danger: false, act: Vec::new() }
    }
}

/// What a page asks the app to do.
pub enum Act {
    Send(Cmd),
    /// Send once the value has stopped changing.
    SendEq([i8; 10]),
    Ask(Dialog),
    Connect(Found, &'static Model),
    /// Connect to an added device, by its address.
    Reconnect(String),
    /// Delete an added device.
    Remove(String),
    Pane(Pane),
    Rescan,
    /// Show a text with an OK button.
    Tell(String, String),
    Disconnect,
    SaveConfig,
    /// The nickname changed.
    Renamed,
    DeletePreset(usize),
    Toast(String),
    /// Explains why something can't be done now.
    Hint(String),
}

/// Collects actions while a page is drawn.
#[derive(Default)]
pub struct Acts(RefCell<Vec<Act>>);

impl Acts {
    pub fn push(&self, a: Act) {
        self.0.borrow_mut().push(a);
    }
    pub fn take(self) -> Vec<Act> {
        self.0.into_inner()
    }
    pub fn send(&self, c: Cmd) {
        self.push(Act::Send(c));
    }
    pub fn ask(&self, title: &str, body: String, confirm: &'static str, cmd: Cmd) {
        self.push(Act::Ask(Dialog {
            title: title.into(),
            body,
            confirm,
            danger: false,
            act: vec![Act::Send(cmd)],
        }));
    }
}

/// Page state that is not a device setting.
#[derive(Default)]
pub struct Draft {
    pub eq: Option<[i8; 10]>,
    pub eq_name: String,
    /// Preset being edited.
    pub eq_edit: Option<usize>,
    pub nick: Option<String>,
    /// When the timecode was last reset.
    pub timecode: Option<Instant>,
    pub testing: Option<Instant>,
}

pub struct RoseApp {
    pub config: Config,
    scan: ScanHandle,
    wake: Waker,
    page: Page,
    pane: Pane,
    conn: Option<Conn>,
    /// Set after the user disconnects, so the app does not reconnect on its own.
    paused: bool,
    next_try: Instant,
    draft: Draft,
    eq_due: Option<(Instant, [i8; 10])>,
    dialog: Option<Dialog>,
    /// The connection popup and when it appeared.
    popup: Option<Instant>,
    toasts: ToastManager,
    logo: TextureHandle,
    titlebar_dark: Option<bool>,
}

impl RoseApp {
    pub fn new(cc: &eframe::CreationContext<'_>, config: Config) -> Self {
        install_fonts(&cc.egui_ctx);
        sync_theme(&cc.egui_ctx, config.theme_mode);
        let ctx = cc.egui_ctx.clone();
        let wake: Waker = Arc::new(move || ctx.request_repaint());
        let logo = cc.egui_ctx.load_texture(
            "logo",
            egui::ColorImage::from_rgba_unmultiplied([128, 128], crate::ICON),
            egui::TextureOptions::LINEAR,
        );
        Self {
            scan: ScanHandle::start(wake.clone()),
            wake,
            page: Page::Device,
            pane: Pane::default(),
            conn: None,
            paused: false,
            next_try: Instant::now(),
            draft: Draft::default(),
            eq_due: None,
            dialog: None,
            popup: None,
            toasts: ToastManager::default(),
            logo,
            titlebar_dark: None,
            config,
        }
    }

    #[cfg(debug_assertions)]
    pub fn show_page(&mut self, page: Page) {
        self.page = page;
    }

    fn open(&mut self, link: Link, model: &'static Model, saved: Saved, sample: bool) {
        self.draft = Draft::default();
        self.eq_due = None;
        self.popup = None;
        let key = saved.key();
        let has_case = model.kind == Kind::Tws && model.battery.contains(&Slot::C);
        let known = saved.bt_mac.and_then(|m| self.config.cases.get(&mac_text(m)));
        let state = State {
            has_case,
            case: known.map(|p| Cell { percent: Some(*p), charging: false }),
            case_old: known.is_some(),
            case_time: self.config.case_times.get(&key).cloned(),
            ..State::default()
        };
        self.conn = Some(Conn {
            link,
            model,
            name: self.config.names.get(&key).unwrap_or(&saved.name).clone(),
            own_name: saved.name.clone(),
            key,
            greeted: false,
            asked: false,
            saved,
            via: None,
            state,
            sample,
            sent: Vec::new(),
            warned: false,
        });
    }

    fn connect(&mut self, d: &Found, model: &'static Model) {
        self.paused = false;
        let saved = Saved {
            model: model.id.clone(),
            name: d.name.clone(),
            bt_mac: d.bt_mac,
            ble_mac: d.ble_mac,
        };
        let target = Target { model, bt_mac: d.bt_mac, ble_mac: d.ble_mac, paired: d.paired };
        self.open(Link::open(target, self.scan.clone(), self.wake.clone()), model, saved, false);
    }

    /// Opens a pretend device.
    #[cfg(debug_assertions)]
    pub fn open_sample(&mut self, m: &'static Model) {
        let saved = Saved { model: m.id.clone(), name: m.title(), bt_mac: None, ble_mac: None };
        self.open(Link::sample(m, self.wake.clone()), m, saved, true);
    }

    /// The user's nickname for a device, else its own name.
    fn name_of(&self, d: &Found) -> String {
        let key = d.bt_mac.or(d.ble_mac).map(mac_text).unwrap_or_default();
        self.config.names.get(&key).unwrap_or(&d.name).clone()
    }

    /// Connects to an added device that Windows has just connected to.
    fn auto_connect(&mut self, devices: &[Found]) {
        if self.conn.is_some() || self.paused || self.dialog.is_some() || Instant::now() < self.next_try {
            return;
        }
        let ready = self.config.devices.iter().find_map(|l| {
            let d = devices.iter().find(|d| (d.active || !d.paired) && same(l, d))?;
            Some((d.clone(), d.model.and_then(by_id).or_else(|| by_id(&l.model))?))
        });
        if let Some((d, m)) = ready {
            self.next_try = Instant::now() + Duration::from_secs(6);
            self.connect(&d, m);
        }
    }

    /// Connects to an added device, also when nothing was heard from it.
    fn reconnect(&mut self, key: &str) {
        let Some(l) = self.config.devices.iter().find(|d| d.key() == key).cloned() else { return };
        let d = self.scan.devices().into_iter().find(|d| same(&l, d)).unwrap_or(Found {
            name: l.name.clone(),
            model: None,
            bt_mac: l.bt_mac,
            ble_mac: l.ble_mac,
            paired: l.bt_mac.is_some(),
            active: false,
        });
        if let Some(m) = d.model.and_then(by_id).or_else(|| by_id(&l.model)) {
            self.connect(&d, m);
        }
    }

    fn receive(&mut self) {
        let Some(c) = &mut self.conn else { return };
        let mut closed = None;
        while let Ok(m) = c.link.rx.try_recv() {
            match m {
                Msg::Open(via) => {
                    c.via = Some(via);
                    if c.model.mic {
                        c.link.send(Cmd::Mic(MicCmd::Meter(true)));
                    }
                    if !c.sample {
                        self.config.remember(&c.saved);
                        self.pane = Pane::Devices;
                        self.config.save();
                    }
                }
                Msg::Note(_) => {}
                Msg::Sent(seq) => {
                    c.sent.push(seq);
                    if c.sent.len() > 24 {
                        c.sent.remove(0);
                    }
                }
                Msg::Event(ev) => {
                    match &ev {
                        Event::Ack { seq, result } if *result != Ack::Ok => {
                            if let Some(i) = c.sent.iter().position(|s| s == seq) {
                                c.sent.remove(i);
                                self.toasts.push(result.message(), None, ToastKind::Error);
                                // Show the setting the device really has.
                                c.link.send(Cmd::Refresh);
                            }
                        }
                        // The time left on a card changes after a job.
                        Event::Mic(MicEvent::CardJob { result: 1.., .. }) => {
                            c.link.send(Cmd::Mic(MicCmd::CardTime));
                        }
                        Event::FitTest(_) => self.draft.testing = None,
                        Event::CustomEq(_) if self.eq_due.is_none() => self.draft.eq = None,
                        _ => {}
                    }
                    c.state.apply(&ev);
                    if matches!(ev, Event::Battery { .. } | Event::Mic(MicEvent::Battery(_))) {
                        warn_low(c, &mut self.toasts);
                        if !std::mem::replace(&mut c.greeted, true) && self.config.popup {
                            self.popup = Some(Instant::now());
                        }
                        let case = c.state.case.and_then(|x| x.percent).filter(|_| !c.state.case_old);
                        if let (true, Some(p), Some(m)) = (has_case(c), case, c.saved.bt_mac) {
                            let now = crate::link::clock().text();
                            c.state.case_time = Some(now.clone());
                            let level = self.config.cases.insert(mac_text(m), p);
                            let time = self.config.case_times.insert(mac_text(m), now.clone());
                            if level != Some(p) || time.as_ref() != Some(&now) {
                                self.config.save();
                            }
                        }
                    }
                }
                Msg::Closed(why) => closed = Some(why),
            }
        }
        if let Some(why) = closed {
            let c = self.conn.take().unwrap();
            self.eq_due = None;
            self.popup = None;
            self.dialog = None;
            self.next_try = Instant::now() + Duration::from_secs(5);
            if why.is_empty() {
                return;
            }
            if c.via.is_some() {
                self.toasts.push(format!("{} disconnected", c.name), None, ToastKind::Error);
            } else if c.asked {
                let text = format!("{why}\n\n{}", pages::connect::help(c.model.kind));
                self.dialog = Some(Dialog::tell("Connection failed".into(), text));
            }
        }
    }

    fn act(&mut self, a: Act) {
        match a {
            Act::Send(cmd) => {
                // A curve still waiting to be sent must not undo the mode just chosen.
                if matches!(cmd, Cmd::Eq(_) | Cmd::Bass(_)) {
                    self.eq_due = None;
                    self.draft.eq = None;
                }
                if let Some(c) = &mut self.conn {
                    for ev in State::expected(&cmd, c.model) {
                        c.state.apply(&ev);
                    }
                    c.link.send(cmd);
                }
            }
            Act::SendEq(b) => {
                self.draft.eq = Some(b);
                self.eq_due = Some((Instant::now() + Duration::from_millis(140), b));
                (self.wake)();
            }
            Act::Ask(d) => self.dialog = Some(d),
            Act::Connect(d, m) => {
                self.connect(&d, m);
                self.ask_help();
            }
            Act::Reconnect(key) => {
                self.reconnect(&key);
                self.ask_help();
            }
            Act::Remove(key) => {
                self.config.forget(&key);
                self.config.save();
            }
            Act::Pane(p) => self.pane = p,
            Act::Rescan => self.scan.rescan(),
            Act::Tell(title, text) => self.dialog = Some(Dialog::tell(title, text)),
            Act::Disconnect => {
                self.conn = None;
                self.paused = true;
                self.eq_due = None;
                self.popup = None;
                self.page = Page::Device;
            }
            Act::SaveConfig => self.config.save(),
            Act::Renamed => {
                self.config.save();
                if let Some(c) = &mut self.conn {
                    c.name = self.config.names.get(&c.key).unwrap_or(&c.own_name).clone();
                }
                self.toasts.push("Nickname saved", None, ToastKind::Success);
            }
            Act::DeletePreset(i) => {
                if i < self.config.eq_presets.len() {
                    self.config.eq_presets.remove(i);
                    self.config.save();
                }
                self.draft.eq_edit = None;
                self.draft.eq_name.clear();
            }
            Act::Hint(t) => self.toasts.push(t, None, ToastKind::Info),
            Act::Toast(t) => self.toasts.push(t, None, ToastKind::Success),
        }
    }

    fn ask_help(&mut self) {
        if let Some(c) = &mut self.conn {
            c.asked = true;
        }
    }

    fn nav_rail(&mut self, ctx: &egui::Context, p: Palette) {
        egui::SidePanel::left("nav_rail")
            .exact_width(116.0)
            .resizable(false)
            .frame(
                egui::Frame::none()
                    .fill(p.surface_container_low)
                    .stroke(Stroke::new(1.0_f32, p.outline_variant))
                    .inner_margin(egui::Margin::symmetric(0.0, 14.0)),
            )
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add(egui::Image::new(&self.logo).fit_to_exact_size(Vec2::splat(40.0)));
                    ui.add_space(6.0);
                    ui.label(display_text("RoseRS", 13.5, p.on_surface));
                });
                ui.add_space(18.0);
                let kind = self.conn.as_ref().map_or(Kind::Tws, |c| c.model.kind);
                for (page, label, icon) in [
                    (Page::Device, "Device", Icon::Device(kind)),
                    (Page::Sound, "Sound", Icon::Sound),
                    (Page::Controls, "Controls", Icon::Controls),
                    (Page::Settings, "Settings", Icon::Settings),
                ] {
                    rail_button(ui, &mut self.page, page, label, icon, p);
                    ui.add_space(4.0);
                }
            });
    }

    fn header(&mut self, ctx: &egui::Context, p: Palette) {
        let kind = self.conn.as_ref().map_or(Kind::Tws, |c| c.model.kind);
        let mic = self.conn.as_ref().is_some_and(|c| c.model.mic);
        let noise = self.conn.as_ref().is_none_or(|c| c.model.noise.is_some());
        let open = self.conn.as_ref().is_some_and(|c| c.via.is_some());
        let (title, icon, about) = match self.page {
            Page::Device if !open => match self.pane {
                Pane::Devices => ("Devices", Icon::Device(kind), "Choose a device to connect"),
                _ => ("Add device", Icon::Search, "ROSE devices near this PC"),
            },
            Page::Device if noise => {
                ("Device", Icon::Device(kind), "Battery, noise control and quick settings")
            }
            Page::Device => ("Device", Icon::Device(kind), "Battery and quick settings"),
            Page::Sound if mic => ("Sound", Icon::Sound, "Gain, tone, noise reduction and output"),
            Page::Sound => ("Sound", Icon::Sound, "Equalizer, codec and listening options"),
            Page::Controls if mic => ("Controls", Icon::Controls, "Recording, storage, remote and timecode"),
            Page::Controls => ("Controls", Icon::Controls, "Touch actions, prompts and finding your device"),
            Page::Settings => ("Settings", Icon::Settings, "Appearance, device options and about"),
        };
        let subtitle = match &self.conn {
            Some(c) if open && self.page != Page::Settings => format!("{} · {about}", c.name),
            _ => about.to_owned(),
        };
        egui::TopBottomPanel::top("header_bar")
            .min_height(62.0)
            .frame(
                egui::Frame::none()
                    .fill(p.surface)
                    .stroke(Stroke::new(1.0_f32, p.outline_variant))
                    .inner_margin(egui::Margin::symmetric(18.0, 12.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (chip, _) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::hover());
                    ui.painter().rect_filled(chip, Rounding::same(12.0), p.primary_container);
                    icons::paint(
                        ui.painter(),
                        icon,
                        chip.center(),
                        20.0,
                        p.on_primary_container,
                        p.primary_container,
                    );
                    ui.add_space(10.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(display_text(title, 17.5, p.on_surface));
                        ui.label(body_text(&subtitle, 11.8, p.on_surface_variant));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| match &self.conn {
                        Some(c) if c.via.is_some() => badge(ui, "CONNECTED", p.success),
                        Some(_) => badge(ui, "CONNECTING", p.primary),
                        None => badge(ui, "NOT CONNECTED", p.outline),
                    });
                });
            });
    }

    /// Slides in when a device connects and leaves by itself.
    fn connected_popup(&mut self, ctx: &egui::Context, p: Palette) {
        const STAY: f32 = 5.0;
        const OUT: f32 = 0.22;
        let (Some(at), Some(c)) = (self.popup, &self.conn) else { return };
        let age = at.elapsed().as_secs_f32();
        if age > STAY || self.dialog.is_some() {
            self.popup = None;
            return;
        }
        // Comes in with a small overshoot, leaves straight.
        let (rise, fade) = if age > STAY - OUT {
            let t = ((STAY - age) / OUT).clamp(0.0, 1.0);
            (t * t, t)
        } else {
            let t = (age / 0.42).min(1.0) - 1.0;
            (1.0 + 2.2 * t * t * t + 1.2 * t * t, (age / 0.2).min(1.0))
        };
        let cells = pages::device::cells(c.model, &c.state);
        let w = (104.0 * cells.len() as f32).max(332.0);
        let mut close = false;
        let r = egui::Area::new(egui::Id::new("connected"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_BOTTOM, vec2(0.0, 90.0 * (1.0 - rise) - 20.0))
            .show(ctx, |ui| {
                ui.set_opacity(fade);
                egui::Frame::none()
                    .fill(p.surface_container)
                    .stroke(Stroke::new(1.0_f32, color_lerp(p.outline_variant, p.primary, 0.35)))
                    .rounding(Rounding::same(28.0))
                    .shadow(egui::epaint::Shadow {
                        offset: vec2(0.0, 14.0),
                        blur: 44.0,
                        spread: 2.0,
                        color: Color32::from_black_alpha(if p.is_dark { 170 } else { 60 }),
                    })
                    .inner_margin(egui::Margin { left: 20.0, right: 20.0, top: 14.0, bottom: 18.0 })
                    .show(ui, |ui| {
                        ui.set_width(w);
                        ui.spacing_mut().item_spacing.y = 0.0;
                        let (pic, _) = ui.allocate_exact_size(vec2(w, 150.0), Sense::hover());
                        crate::ui::art::device(ui.painter(), c.model.kind, pic, p);
                        let x = Rect::from_center_size(pic.right_top() + vec2(-10.0, 14.0), Vec2::splat(30.0));
                        close = close_button(ui, x, "close popup");
                        let (line, _) = ui.allocate_exact_size(vec2(w, 26.0), Sense::hover());
                        crate::ui::kit::text_in(ui, line, &c.name, font_bold(19.0), p.on_surface);
                        ui.add_space(2.0);
                        let (line, _) = ui.allocate_exact_size(vec2(w, 18.0), Sense::hover());
                        let g = ui.painter().layout_no_wrap("Connected".into(), font_medium(12.4), p.success);
                        let left = line.center().x - (g.size().x + 14.0) / 2.0;
                        ui.painter().circle_filled(Pos2::new(left + 4.0, line.center().y), 4.0, p.success);
                        ui.painter().galley(
                            Pos2::new(left + 14.0, line.center().y - g.size().y / 2.0),
                            g,
                            p.success,
                        );
                        ui.add_space(14.0);
                        let (row, _) = ui.allocate_exact_size(vec2(w, 98.0), Sense::hover());
                        ui.painter().rect_filled(
                            row,
                            Rounding::same(20.0),
                            color_lerp(p.surface_container, p.surface_container_high, 0.6),
                        );
                        let step = w / cells.len().max(1) as f32;
                        for (i, cell) in cells.iter().enumerate() {
                            let r = Rect::from_min_size(
                                row.min + vec2(step * i as f32, 0.0),
                                vec2(step, row.height()),
                            );
                            if i > 0 {
                                ui.painter().vline(
                                    r.left(),
                                    (r.top() + 26.0)..=(r.bottom() - 26.0),
                                    Stroke::new(1.0_f32, p.outline_variant),
                                );
                            }
                            // The rings fill while the popup arrives.
                            crate::ui::kit::battery_ring(ui, r, cell, ((age - 0.15) / 0.7).clamp(0.0, 1.0));
                        }
                    });
            })
            .response;
        // Stays while the pointer is on it.
        if r.contains_pointer() && age > 1.0 && age < STAY - OUT {
            self.popup = Some(Instant::now() - Duration::from_secs_f32(1.0));
        }
        if close {
            self.popup = Instant::now().checked_sub(Duration::from_secs_f32(STAY - OUT));
        }
        let moving = age < 1.0 || age > STAY - OUT;
        let wait = if moving { 0.012 } else { (STAY - OUT - age).clamp(0.012, 0.2) };
        ctx.request_repaint_after(Duration::from_secs_f32(wait));
    }

    fn dialog(&mut self, ctx: &egui::Context, p: Palette) {
        let show = ctx.animate_bool_with_time(egui::Id::new("dialog shown"), self.dialog.is_some(), 0.16);
        let Some(d) = &self.dialog else { return };
        let mut done = None;
        egui::Area::new(egui::Id::new("dim"))
            .order(egui::Order::Middle)
            .fixed_pos(Pos2::ZERO)
            .show(ctx, |ui| {
                let r = ctx.screen_rect();
                ui.painter().rect_filled(r, Rounding::ZERO, Color32::from_black_alpha((130.0 * show) as u8));
                if ui.allocate_rect(r, Sense::click()).clicked() {
                    done = Some(false);
                }
            });
        let ease = 1.0 - (1.0 - show).powi(3);
        egui::Area::new(egui::Id::new("dialog"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 18.0 * (1.0 - ease)))
            .show(ctx, |ui| {
                ui.set_opacity(show);
                let mut f = m3_card_frame(24.0);
                f.rounding = Rounding::same(28.0);
                f.shadow = egui::epaint::Shadow {
                    offset: vec2(0.0, 14.0),
                    blur: 44.0,
                    spread: 2.0,
                    color: Color32::from_black_alpha(if p.is_dark { 170 } else { 60 }),
                };
                f.show(ui, |ui| {
                    ui.set_width(390.0);
                    let col = if d.danger { p.danger } else { p.primary };
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
                    crate::ui::kit::chip_icon(ui, Icon::Info, r.center(), 44.0, col, 0.15);
                    ui.add_space(8.0);
                    ui.label(display_text(&d.title, 18.0, p.on_surface));
                    ui.add_space(4.0);
                    ui.label(body_text(&d.body, 13.0, p.on_surface_variant));
                    ui.add_space(18.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let b = if d.danger { m3_danger_button } else { m3_filled_button };
                        if ui.add(b(d.confirm, vec2(112.0, 38.0), true)).clicked() {
                            done = Some(true);
                        }
                        if !d.act.is_empty() && ui.add(m3_tonal_button("Cancel", vec2(96.0, 38.0), true)).clicked() {
                            done = Some(false);
                        }
                    });
                });
            });
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            done = Some(false);
        } else if ctx.input(|i| i.key_pressed(egui::Key::Enter)) && !d.danger {
            done = Some(true);
        }
        if let Some(ok) = done {
            let d = self.dialog.take().unwrap();
            if ok {
                d.act.into_iter().for_each(|a| self.act(a));
            }
        }
    }
}

/// A found device is one the user added.
fn same(l: &Saved, d: &Found) -> bool {
    (l.bt_mac.is_some() && d.bt_mac == l.bt_mac) || (l.ble_mac.is_some() && d.ble_mac == l.ble_mac)
}

fn has_case(c: &Conn) -> bool {
    c.state.has_case && !c.sample
}

/// Keeps the window size for the next start.
fn remember_size(ctx: &egui::Context, cfg: &mut Config) {
    ctx.input(|i| {
        let v = i.viewport();
        let plain = !v.maximized.unwrap_or(false) && !v.minimized.unwrap_or(false) && !v.fullscreen.unwrap_or(false);
        if let (true, Some(r)) = (plain, v.inner_rect) {
            if r.width() > 100.0 && r.height() > 100.0 {
                cfg.window = Some([r.width(), r.height()]);
            }
        }
    });
}

fn warn_low(c: &mut Conn, toasts: &mut ToastManager) {
    let tws = c.model.kind == Kind::Tws;
    let text: Vec<String> = pages::device::cells(c.model, &c.state)
        .iter()
        // The case of earphones is not worth a warning.
        .filter(|b| !(tws && b.label == "Case") && !b.charging)
        .filter_map(|b| b.percent.filter(|p| *p <= 20 && *p > 0).map(|p| format!("{} {p}%", b.label)))
        .collect();
    if text.is_empty() {
        c.warned = false;
    } else if !std::mem::replace(&mut c.warned, true) {
        toasts.push(format!("Low battery: {}", text.join(", ")), None, ToastKind::Error);
        flash_window();
    }
}

impl eframe::App for RoseApp {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let p = sync_theme(ctx, self.config.theme_mode);
        if self.titlebar_dark != Some(p.is_dark) {
            crate::system::apply_dwm_titlebar_theme(p.is_dark);
            self.titlebar_dark = Some(p.is_dark);
        }
        let devices = self.scan.devices();
        self.receive();
        self.auto_connect(&devices);
        self.scan.pause(self.conn.as_ref().is_some_and(|c| c.via.is_some()));
        remember_size(ctx, &mut self.config);
        if let Some((due, b)) = self.eq_due {
            let now = Instant::now();
            if now >= due {
                self.eq_due = None;
                self.act(Act::Send(Cmd::CustomEq(b)));
            } else {
                ctx.request_repaint_after(due - now);
            }
        }
        // Keeps the theme, retries and time-outs current while nothing happens.
        ctx.request_repaint_after(Duration::from_secs(2));

        self.nav_rail(ctx, p);
        self.header(ctx, p);
        let acts = Acts::default();
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(p.surface).inner_margin(egui::Margin {
                left: 16.0,
                right: 6.0,
                top: 14.0,
                bottom: 0.0,
            }))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt(self.page as u8)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        // On wide windows the content stays readable in the middle.
                        let side = ((ui.available_width() - 10.0 - MAX_WIDTH) / 2.0).max(0.0).floor();
                        egui::Frame::none()
                            .inner_margin(egui::Margin { left: side, right: side + 10.0, ..Default::default() })
                            .show(ui, |ui| {
                                ui.add_enabled_ui(self.dialog.is_none(), |ui| {
                                    self.page_body(ui, &devices, &acts);
                                });
                                ui.add_space(10.0);
                            });
                    });
            });
        for a in acts.take() {
            self.act(a);
        }
        self.connected_popup(ctx, p);
        self.dialog(ctx, p);
        self.toasts.render(ctx);
    }

    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.conn = None;
        self.config.save();
    }
}

impl RoseApp {
    fn page_body(&mut self, ui: &mut egui::Ui, devices: &[Found], acts: &Acts) {
        if self.page == Page::Settings {
            let dev = self.conn.as_ref().filter(|c| c.via.is_some()).map(|c| pages::settings::Device {
                model: c.model,
                key: c.key.clone(),
                own_name: &c.own_name,
            });
            return pages::settings::show(ui, &mut self.config, dev, &mut self.draft, acts);
        }
        let open = self.conn.as_ref().filter(|c| c.via.is_some());
        let Some(c) = open else {
            if self.page != Page::Device {
                return pages::connect::empty(ui);
            }
            let name = |key: &str, own: &str| self.config.names.get(key).map_or(own, |n| n).to_owned();
            let view = pages::connect::View {
                mine: self
                    .config
                    .devices
                    .iter()
                    .map(|d| (d, name(&d.key(), &d.name), d.key()))
                    .collect(),
                nearby: devices
                    .iter()
                    .filter(|d| d.model.is_some() && (d.active || d.ble_mac.is_some()))
                    .map(|d| (d.clone(), self.name_of(d)))
                    .collect(),
                audio: devices.iter().filter(|d| d.active).cloned().collect(),
                radio: self.scan.radio(),
                connecting: self.conn.as_ref().map(|c| c.key.as_str()),
            };
            return pages::connect::show(ui, &view, &mut self.pane, acts);
        };
        let (m, s) = (c.model, &c.state);
        match self.page {
            Page::Device => {
                pages::device::show(ui, c, self.config.single_anc.contains(&c.key), acts)
            }
            Page::Sound if m.mic => pages::mic::sound(ui, &s.mic, acts),
            Page::Controls if m.mic => pages::mic::controls(ui, &s.mic, &mut self.draft, acts),
            Page::Sound => {
                pages::sound::show(ui, m, s, &mut self.draft, &mut self.config, acts)
            }
            Page::Controls => pages::controls::show(ui, m, s, &mut self.draft, acts),
            Page::Settings => {}
        }
    }
}

fn rail_button(ui: &mut egui::Ui, active: &mut Page, page: Page, label: &str, icon: Icon, p: Palette) {
    let selected = *active == page;
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 60.0), Sense::click());
    hand_on_hover(&resp);
    let sel = ui.ctx().animate_bool_with_time(resp.id.with("rail_sel"), selected, 0.14);
    let hov = ui.ctx().animate_bool_with_time(resp.id.with("rail_hov"), resp.hovered(), 0.10);
    let pill = Rect::from_center_size(
        Pos2::new(rect.center().x, rect.top() + 21.0),
        vec2(58.0, 32.0),
    );
    let bg = color_lerp(
        color_lerp(Color32::TRANSPARENT, p.surface_container_high, hov * 0.8),
        p.primary_container,
        sel,
    );
    if bg.a() > 0 {
        ui.painter().rect_filled(pill, Rounding::same(16.0), bg);
    }
    let col = color_lerp(p.on_surface_variant, p.on_primary_container, sel);
    let cut = if sel > 0.5 { p.primary_container } else { p.surface_container_low };
    icons::paint(ui.painter(), icon, pill.center(), 22.0, col, cut);
    ui.painter().text(
        Pos2::new(rect.center().x, rect.top() + 47.0),
        Align2::CENTER_CENTER,
        label,
        if selected { font_medium(11.4) } else { FontId::proportional(11.2) },
        color_lerp(p.on_surface_variant, p.on_surface, sel),
    );
    if resp.clicked() {
        *active = page;
    }
}
