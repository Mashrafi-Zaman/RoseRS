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
use crate::pages;
use crate::proto::{Ack, Cell, Cmd, Event, MicCmd, MicEvent};
use crate::state::State;
use crate::system::flash_window;
use crate::ui::icons::{self, Icon};
use crate::ui::kit::badge;
use crate::ui::toast::{ToastKind, ToastManager};
use crate::ui::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Device,
    Sound,
    Controls,
    Settings,
}

/// A connection attempt or an open connection.
pub struct Conn {
    link: Link,
    pub model: &'static Model,
    pub name: String,
    pub saved: Saved,
    pub via: Option<Via>,
    pub state: State,
    preview: bool,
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

/// What a page asks the app to do.
pub enum Act {
    Send(Cmd),
    /// Send once the value has stopped changing.
    SendEq([i8; 10]),
    Ask(Dialog),
    Connect(Found, &'static Model),
    Preview(&'static Model),
    Disconnect,
    SaveConfig,
    Toast(String),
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
    pub preview: Option<usize>,
    pub testing: Option<Instant>,
}

pub struct RoseApp {
    pub config: Config,
    scan: ScanHandle,
    wake: Waker,
    page: Page,
    conn: Option<Conn>,
    /// Set after the user disconnects, so the app does not reconnect on its own.
    paused: bool,
    next_try: Instant,
    last_error: Option<String>,
    draft: Draft,
    eq_due: Option<(Instant, [i8; 10])>,
    dialog: Option<Dialog>,
    toasts: ToastManager,
    logo: TextureHandle,
    titlebar_dark: Option<bool>,
}

impl RoseApp {
    pub fn new(cc: &eframe::CreationContext<'_>, config: Config, preview: Option<&'static Model>) -> Self {
        install_fonts(&cc.egui_ctx);
        sync_theme(&cc.egui_ctx, config.theme_mode);
        let ctx = cc.egui_ctx.clone();
        let wake: Waker = Arc::new(move || ctx.request_repaint());
        let logo = cc.egui_ctx.load_texture(
            "logo",
            egui::ColorImage::from_rgba_unmultiplied([128, 128], crate::ICON),
            egui::TextureOptions::LINEAR,
        );
        let mut app = Self {
            scan: ScanHandle::start(wake.clone()),
            wake,
            page: Page::Device,
            conn: None,
            paused: false,
            next_try: Instant::now(),
            last_error: None,
            draft: Draft::default(),
            eq_due: None,
            dialog: None,
            toasts: ToastManager::default(),
            logo,
            titlebar_dark: None,
            config,
        };
        if let Some(m) = preview {
            app.preview(m);
        }
        app
    }

    pub fn show_page(&mut self, page: Page) {
        self.page = page;
    }

    fn open(&mut self, model: &'static Model, saved: Saved, paired: bool, preview: bool) {
        let target = Target {
            model,
            bt_mac: saved.bt_mac,
            ble_mac: saved.ble_mac,
            paired,
            preview,
        };
        self.draft = Draft { preview: self.draft.preview, ..Draft::default() };
        self.eq_due = None;
        let has_case = model.kind == Kind::Tws && model.battery.contains(&Slot::C);
        let known = saved.bt_mac.and_then(|m| self.config.cases.get(&mac_text(m)));
        let state = State {
            has_case,
            case: known.map(|p| Cell { percent: Some(*p), charging: false }),
            case_old: known.is_some(),
            ..State::default()
        };
        self.conn = Some(Conn {
            link: Link::open(target, self.scan.clone(), self.wake.clone()),
            model,
            name: saved.name.clone(),
            saved,
            via: None,
            state,
            preview,
            sent: Vec::new(),
            warned: false,
        });
    }

    fn connect(&mut self, d: &Found, model: &'static Model) {
        self.paused = false;
        self.last_error = None;
        let saved = Saved {
            model: model.id.clone(),
            name: d.name.clone(),
            bt_mac: d.bt_mac,
            ble_mac: d.ble_mac,
        };
        self.open(model, saved, d.paired, false);
    }

    fn preview(&mut self, m: &'static Model) {
        let saved = Saved { model: m.id.clone(), name: m.title(), bt_mac: None, ble_mac: None };
        self.open(m, saved, false, true);
    }

    /// Model to use for a found device: the user's own choice first.
    fn model_for(&self, d: &Found) -> Option<&'static Model> {
        let own = d.bt_mac.and_then(|m| self.config.models.get(&mac_text(m)));
        own.and_then(|id| by_id(id)).or_else(|| by_id(d.model?))
    }

    /// Connects to the last device, or on first use to the only one that is on.
    fn auto_connect(&mut self, devices: &[Found]) {
        if self.conn.is_some() || self.paused || !self.config.auto_connect {
            return;
        }
        if Instant::now() < self.next_try {
            return;
        }
        let pick = match &self.config.last {
            Some(l) => devices.iter().find(|d| {
                (d.active || !d.paired)
                    && ((l.bt_mac.is_some() && d.bt_mac == l.bt_mac)
                        || (l.ble_mac.is_some() && d.ble_mac == l.ble_mac))
            }),
            None => {
                let mut on = devices.iter().filter(|d| d.active && self.model_for(d).is_some());
                on.next().filter(|_| on.next().is_none())
            }
        };
        if let Some(d) = pick.cloned() {
            let saved = self.config.last.as_ref().and_then(|l| by_id(&l.model));
            if let Some(m) = self.model_for(&d).or(saved) {
                self.next_try = Instant::now() + Duration::from_secs(6);
                self.connect(&d, m);
            }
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
                    if !c.preview {
                        self.config.last = Some(c.saved.clone());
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
                    if matches!(ev, Event::Battery { .. }) {
                        if self.config.low_battery {
                            warn_low(c, &mut self.toasts);
                        }
                        let case = c.state.case.and_then(|x| x.percent).filter(|_| !c.state.case_old);
                        if let (true, Some(p), Some(m)) = (has_case(c), case, c.saved.bt_mac) {
                            if self.config.cases.insert(mac_text(m), p) != Some(p) {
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
            self.next_try = Instant::now() + Duration::from_secs(5);
            if !why.is_empty() {
                // Repeating the same reason on every retry would only be noise.
                if self.last_error.as_ref() != Some(&why) {
                    let title = if c.via.is_some() {
                        format!("{} disconnected", c.name)
                    } else {
                        format!("Could not connect to {}", c.name)
                    };
                    self.toasts.push(title, None, ToastKind::Error);
                }
                self.last_error = Some(why);
            }
        }
    }

    fn act(&mut self, a: Act) {
        match a {
            Act::Send(cmd) => {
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
                if let Some(mac) = d.bt_mac {
                    if d.model != Some(m.id.as_str()) {
                        self.config.models.insert(mac_text(mac), m.id.clone());
                        self.config.save();
                    }
                }
                self.connect(&d, m);
            }
            Act::Preview(m) => self.preview(m),
            Act::Disconnect => {
                self.conn = None;
                self.paused = true;
                self.last_error = None;
                self.eq_due = None;
                self.page = Page::Device;
            }
            Act::SaveConfig => self.config.save(),
            Act::Toast(t) => self.toasts.push(t, None, ToastKind::Success),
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
                let remaining = ui.available_height();
                ui.add_space((remaining - 120.0).max(12.0));
                ui.horizontal(|ui| {
                    ui.add_space(11.0);
                    if m3_vertical_theme_selector(
                        ui,
                        &mut self.config.theme_mode,
                        |ui, c| icons::draw_sun_icon(ui, 13.0, c),
                        |ui, c, cut| icons::draw_moon_icon(ui, 13.0, c, cut),
                        |ui, c| icons::draw_monitor_icon(ui, 13.0, c),
                    ) {
                        self.config.save();
                        sync_theme(ctx, self.config.theme_mode);
                    }
                });
                ui.add_space(8.0);
                ui.vertical_centered(|ui| {
                    ui.label(body_text(
                        concat!("v", env!("CARGO_PKG_VERSION")),
                        11.0,
                        p.on_surface_variant,
                    ));
                });
            });
    }

    fn header(&mut self, ctx: &egui::Context, p: Palette) {
        let kind = self.conn.as_ref().map_or(Kind::Tws, |c| c.model.kind);
        let mic = self.conn.as_ref().is_some_and(|c| c.model.mic);
        let noise = self.conn.as_ref().is_none_or(|c| c.model.noise.is_some());
        let (title, icon, about) = match self.page {
            Page::Device if noise => {
                ("Device", Icon::Device(kind), "Battery, noise control and quick settings")
            }
            Page::Device => ("Device", Icon::Device(kind), "Battery and quick settings"),
            Page::Sound if mic => ("Sound", Icon::Sound, "Gain, tone, noise reduction and output"),
            Page::Sound => ("Sound", Icon::Sound, "Equalizer, codec and listening options"),
            Page::Controls if mic => ("Controls", Icon::Controls, "Recording, storage, remote and timecode"),
            Page::Controls => ("Controls", Icon::Controls, "Touch actions, prompts and finding your device"),
            Page::Settings => ("Settings", Icon::Settings, "Connection and app behavior"),
        };
        let subtitle = match &self.conn {
            Some(c) if self.page != Page::Settings => format!("{} · {about}", c.name),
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
                        Some(c) if c.preview => badge(ui, "PREVIEW", p.warning),
                        Some(c) if c.via.is_some() => badge(ui, "CONNECTED", p.success),
                        Some(_) => badge(ui, "CONNECTING", p.primary),
                        None => badge(ui, "NOT CONNECTED", p.outline),
                    });
                });
            });
    }

    fn dialog(&mut self, ctx: &egui::Context, p: Palette) {
        let Some(d) = &self.dialog else { return };
        let mut done = None;
        egui::Area::new(egui::Id::new("dim"))
            .order(egui::Order::Middle)
            .fixed_pos(Pos2::ZERO)
            .show(ctx, |ui| {
                let r = ctx.screen_rect();
                ui.painter().rect_filled(r, Rounding::ZERO, Color32::from_black_alpha(120));
                if ui.allocate_rect(r, Sense::click()).clicked() {
                    done = Some(false);
                }
            });
        egui::Area::new(egui::Id::new("dialog"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                m3_card_frame(22.0).show(ui, |ui| {
                    ui.set_width(340.0);
                    ui.label(display_text(&d.title, 16.0, p.on_surface));
                    ui.add_space(6.0);
                    ui.label(body_text(&d.body, 12.8, p.on_surface_variant));
                    ui.add_space(16.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let b = if d.danger { m3_danger_button } else { m3_filled_button };
                        if ui.add(b(d.confirm, vec2(110.0, 36.0), true)).clicked() {
                            done = Some(true);
                        }
                        if ui.add(m3_tonal_button("Cancel", vec2(90.0, 36.0), true)).clicked() {
                            done = Some(false);
                        }
                    });
                });
            });
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            done = Some(false);
        }
        if let Some(ok) = done {
            let d = self.dialog.take().unwrap();
            if ok {
                d.act.into_iter().for_each(|a| self.act(a));
            }
        }
    }
}

fn has_case(c: &Conn) -> bool {
    c.state.has_case && !c.preview
}

fn warn_low(c: &mut Conn, toasts: &mut ToastManager) {
    let s = &c.state;
    let low = |x: &Option<Cell>| {
        x.and_then(|x| x.percent.filter(|p| *p <= 20 && *p > 0 && !x.charging))
    };
    let parts = if c.model.kind == Kind::Tws {
        vec![("Left", low(&s.left)), ("Right", low(&s.right))]
    } else {
        vec![("Battery", low(&s.case))]
    };
    let text: Vec<String> =
        parts.iter().filter_map(|(n, v)| v.map(|v| format!("{n} {v}%"))).collect();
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
                        egui::Frame::none()
                            .inner_margin(egui::Margin { right: 10.0, ..Default::default() })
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
            return pages::settings::show(ui, &mut self.config, acts);
        }
        let open = self.conn.as_ref().filter(|c| c.via.is_some());
        let Some(c) = open else {
            if self.page != Page::Device {
                return pages::connect::empty(ui);
            }
            let choice: Vec<_> = devices.iter().map(|d| (d.clone(), self.model_for(d))).collect();
            return pages::connect::show(
                ui,
                pages::connect::View {
                    devices: &choice,
                    radio: self.scan.radio(),
                    connecting: self.conn.as_ref().map(|c| c.name.as_str()),
                    waiting: self
                        .config
                        .last
                        .as_ref()
                        .filter(|_| self.config.auto_connect && !self.paused)
                        .map(|l| l.name.as_str()),
                    error: self.last_error.as_deref(),
                },
                &mut self.draft,
                acts,
            );
        };
        let (m, s) = (c.model, &c.state);
        match self.page {
            Page::Device => pages::device::show(ui, c, acts),
            Page::Sound if m.mic => pages::mic::sound(ui, &s.mic, acts),
            Page::Controls if m.mic => pages::mic::controls(ui, &s.mic, acts),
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
