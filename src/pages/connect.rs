//! Shown while no device is connected: the user's devices, and adding one.

use std::f32::consts::TAU;
use std::time::{Duration, Instant};

use eframe::egui::{self, pos2, vec2, Align2, Rect, Sense, Stroke, Ui};

use crate::app::{Act, Acts, Dialog};
use crate::config::Saved;
use crate::link::{mac_text, Found};
use crate::pictures::View as Side;
use crate::ui::art::{self, Art};
use crate::model::{by_id, models, Kind, Model};
use crate::ui::icons::{arc, paint, Icon};
use crate::ui::kit::*;
use crate::ui::*;

/// Which screen is open.
#[derive(Default)]
pub enum Pane {
    /// Devices added before.
    #[default]
    Devices,
    /// Searching for new ones.
    Add,
    /// Finding out why a device does not appear.
    Check(Check),
}

#[derive(Default)]
pub struct Check {
    /// Address of the connected device to look for.
    pub mac: Option<u64>,
    pub model: Option<usize>,
    pub since: Option<Instant>,
    pub result: Option<Verdict>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    /// Found, and ready to connect.
    Match(Found),
    /// The chosen model is nearby under another address.
    OtherAddress,
    /// The address is right but it is another model.
    OtherModel(&'static str),
    Nothing,
}

pub struct View<'a> {
    /// Devices added before, with the name to show and its address.
    pub mine: Vec<(&'a Saved, String, String)>,
    /// ROSE devices in range.
    pub nearby: Vec<(Found, String)>,
    /// Audio devices Windows is connected to.
    pub audio: Vec<Found>,
    pub radio: Option<bool>,
    /// Address of the device being connected.
    pub connecting: Option<&'a str>,
}

const DETECT: Duration = Duration::from_secs(8);

pub fn show(ui: &mut Ui, v: &View, pane: &mut Pane, acts: &Acts) {
    if v.radio == Some(false) {
        card(ui, |ui| {
            section(
                ui,
                Icon::Info,
                "Bluetooth is off",
                "Turn it on in Windows, and let apps use Bluetooth, to find and connect devices",
            );
            if ui.add(m3_filled_button("Bluetooth settings", vec2(160.0, 34.0), true)).clicked() {
                crate::system::open_bluetooth_settings();
            }
        });
    }
    match pane {
        Pane::Devices if v.mine.is_empty() => welcome(ui, acts),
        Pane::Devices => mine(ui, v, acts),
        Pane::Add => add(ui, v, acts),
        Pane::Check(c) => check(ui, v, c, acts),
    }
}

/// Nothing added yet.
fn welcome(ui: &mut Ui, acts: &Acts) {
    let p = palette();
    card(ui, |ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(18.0);
            let (r, _) = ui.allocate_exact_size(vec2(340.0, 190.0), Sense::hover());
            art::device(ui.painter(), Art::Kind(Kind::Tws), r, p);
            ui.add_space(10.0);
            ui.label(display_text("Add your first device", 20.0, p.on_surface));
            ui.label(body_text(
                "Pair it in Windows Bluetooth settings first, then add it here.",
                12.8,
                p.on_surface_variant,
            ));
            ui.add_space(14.0);
            if ui.add(m3_filled_button("Add device", vec2(170.0, 40.0), true)).clicked() {
                acts.push(Act::Pane(Pane::Add));
            }
            ui.add_space(26.0);
        });
    });
}

/// Lays out `n` tiles in equal columns.
fn grid(ui: &mut Ui, n: usize, mut add: impl FnMut(&mut Ui, usize, egui::Vec2)) {
    let cols = ((ui.available_width() + GAP) / 260.0).floor().max(2.0);
    let w = ((ui.available_width() - GAP * (cols - 1.0)) / cols).floor();
    let all: Vec<usize> = (0..n).collect();
    for line in all.chunks(cols as usize) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            for i in line {
                add(ui, *i, vec2(w, 212.0));
            }
        });
        ui.add_space(GAP - ui.spacing().item_spacing.y);
    }
}

/// A device as a large button: (clicked, remove clicked).
fn tile(ui: &mut Ui, size: egui::Vec2, key: &str, model: &str, name: &str, busy: bool, state: &str, remove: bool) -> (bool, bool) {
    let p = palette();
    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
    let resp = ui.interact(r, ui.id().with(("device", key)), Sense::click());
    hand_on_hover(&resp);
    let h = ui.ctx().animate_bool_with_time(resp.id.with("hov"), resp.hovered() || busy, 0.12);
    let f = m3_card_frame(0.0);
    ui.painter().add(f.shadow.as_shape(r, f.rounding));
    ui.painter().rect(
        r,
        f.rounding,
        p.surface_container,
        Stroke::new(1.0 + 0.4 * h, color_lerp(p.outline_variant, p.primary, h)),
    );
    let pic = Rect::from_min_max(r.min + vec2(6.0, 8.0), pos2(r.right() - 6.0, r.top() + 146.0));
    let art = by_id(model).map_or(Art::Kind(Kind::Tws), |m| Art::Device(m, key, Side::Whole));
    art::device(ui.painter(), art, pic, p);
    let line = |y: f32| Rect::from_center_size(pos2(r.center().x, r.bottom() - y), vec2(r.width() - 28.0, 18.0));
    text_in(ui, line(44.0), name, font_bold(14.0), p.on_surface);
    if busy {
        let t = ui.input(|i| i.time) as f32;
        let a = (t * 1.1).fract() * TAU;
        let c = pos2(r.center().x - 44.0, line(22.0).center().y);
        arc(ui.painter(), c, 6.0, a, a + 4.2, Stroke::new(2.0_f32, p.primary));
        ui.ctx().request_repaint_after(Duration::from_millis(33));
    }
    text_in(ui, line(22.0), state, font_medium(12.2), p.primary);
    let mut gone = false;
    if remove {
        let x = Rect::from_center_size(pos2(r.right() - 24.0, r.top() + 24.0), vec2(28.0, 28.0));
        let d = ui.interact(x, resp.id.with("remove"), Sense::click()).on_hover_text("Remove");
        hand_on_hover(&d);
        if d.hovered() {
            ui.painter().circle_filled(x.center(), 14.0, p.surface_container_high);
        }
        let col = if d.hovered() { p.danger } else { p.on_surface_variant };
        for m in [vec2(4.5, 4.5), vec2(4.5, -4.5)] {
            ui.painter().line_segment([x.center() - m, x.center() + m], Stroke::new(1.7_f32, col));
        }
        gone = d.clicked();
    }
    (resp.clicked() && !gone, gone)
}

fn mine(ui: &mut Ui, v: &View, acts: &Acts) {
    let p = palette();
    grid(ui, v.mine.len() + 1, |ui, i, size| {
        let Some((d, name, key)) = v.mine.get(i) else {
            let (r, _) = ui.allocate_exact_size(size, Sense::hover());
            let resp = ui.interact(r, ui.id().with("add device"), Sense::click());
            hand_on_hover(&resp);
            let h = ui.ctx().animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.12);
            let line = color_lerp(p.outline_variant, p.primary, h);
            ui.painter().rect(r, m3_card_frame(0.0).rounding, p.surface_container_low, Stroke::new(1.2_f32, line));
            let c = r.center() - vec2(0.0, 14.0);
            ui.painter().circle_filled(c, 28.0, p.primary_container);
            for m in [vec2(9.0, 0.0), vec2(0.0, 9.0)] {
                ui.painter().line_segment([c - m, c + m], Stroke::new(2.4_f32, p.on_primary_container));
            }
            ui.painter().text(c + vec2(0.0, 48.0), Align2::CENTER_CENTER, "Add device", font_medium(13.4), p.on_surface);
            if resp.clicked() {
                acts.push(Act::Pane(Pane::Add));
            }
            return;
        };
        let busy = v.connecting == Some(key.as_str());
        let state = if busy { "Connecting" } else { "Connect" };
        match tile(ui, size, key, &d.model, name, busy, state, true) {
            (_, true) => acts.push(Act::Ask(Dialog {
                title: format!("Remove {name}?"),
                body: "Its nickname and other data in this app are deleted. To control it again, add it again.".into(),
                confirm: "Remove",
                danger: true,
                act: vec![Act::Remove(key.clone())],
            })),
            (true, _) if busy => acts.push(Act::Disconnect),
            (true, _) => acts.push(Act::Reconnect(key.clone())),
            _ => {}
        }
    });
}

/// Card heading with a way back on the left.
fn top_bar(ui: &mut Ui, title: &str, sub: &str, to: Pane, acts: &Acts) -> Rect {
    let p = palette();
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::hover());
    let b = Rect::from_center_size(pos2(r.left() + 19.0, r.center().y), vec2(38.0, 38.0));
    let resp = ui.interact(b, ui.id().with("back"), Sense::click()).on_hover_text("Back");
    hand_on_hover(&resp);
    let h = ui.ctx().animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.12);
    let fill = color_lerp(p.surface_container_high, p.surface_container_highest, h);
    ui.painter().circle_filled(b.center(), 19.0, fill);
    paint(ui.painter(), Icon::Back, b.center(), 18.0, p.on_surface, fill);
    if resp.clicked() {
        acts.push(Act::Pane(to));
    }
    let x = b.right() + 14.0;
    let paint = ui.painter();
    paint.text(pos2(x, r.center().y - 9.0), Align2::LEFT_CENTER, title, font_bold(15.5), p.on_surface);
    paint.text(pos2(x, r.center().y + 10.0), Align2::LEFT_CENTER, sub, font_regular(12.0), p.on_surface_variant);
    r
}

fn add(ui: &mut Ui, v: &View, acts: &Acts) {
    let p = palette();
    card(ui, |ui| {
        let n = v.nearby.len();
        let (title, sub) = match n {
            0 => ("Searching for devices", "Switch your device on and keep it near this PC"),
            1 => ("1 device found", "Select it to connect. The search goes on."),
            _ => ("Devices found", "Select one to connect. The search goes on."),
        };
        let title = if n > 1 { format!("{n} devices found") } else { title.to_owned() };
        let bar = top_bar(ui, &title, sub, Pane::Devices, acts);
        let again = Rect::from_min_max(pos2(bar.right() - 128.0, bar.top() + 1.0), bar.max - vec2(0.0, 1.0));
        let b = egui::UiBuilder::new().max_rect(again).layout(egui::Layout::right_to_left(egui::Align::Center));
        if ui.new_child(b).add(m3_tonal_button("Search again", vec2(124.0, 34.0), true)).clicked() {
            acts.push(Act::Rescan);
        }
        ui.add_space(8.0);
        if n == 0 {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 300.0), Sense::hover());
            let c = r.center();
            radar(ui, c, 40.0, 142.0);
            let fill = color_lerp(p.surface_container, p.primary, 0.18);
            ui.painter().circle_filled(c, 40.0, fill);
            paint(ui.painter(), Icon::Search, c + vec2(1.0, 1.0), 38.0, p.primary, fill);
            return;
        }
        let slot = vec2(264.0, 312.0);
        let cols = ((ui.available_width() / slot.x) as usize).clamp(1, n);
        let size = vec2(ui.available_width(), slot.y * n.div_ceil(cols) as f32);
        let (area, _) = ui.allocate_exact_size(size, Sense::hover());
        for (i, (d, name)) in v.nearby.iter().enumerate() {
            let Some(m) = d.model.and_then(by_id) else { continue };
            let (line, col) = (i / cols, i % cols);
            let in_line = (n - line * cols).min(cols) as f32;
            let c = pos2(
                area.center().x + (col as f32 - (in_line - 1.0) / 2.0) * slot.x,
                area.top() + slot.y * (line as f32 + 0.5),
            );
            let key = d.bt_mac.or(d.ble_mac).map(mac_text).unwrap_or_default();
            let busy = v.connecting == Some(key.as_str());
            if spot(ui, Rect::from_center_size(c, slot), &key, m, d, name, busy) {
                acts.push(if busy { Act::Disconnect } else { Act::Connect(d.clone(), m) });
            }
        }
    });
    card(ui, |ui| {
        // A connected device that does not show up can be examined.
        let missing = v.audio.iter().any(|a| !v.nearby.iter().any(|(d, _)| d.bt_mac == a.bt_mac));
        let w = ui.available_width();
        let (r, _) = ui.allocate_exact_size(vec2(w, 40.0), Sense::hover());
        chip_icon(ui, Icon::Info, pos2(r.left() + 19.0, r.center().y), 38.0, p.primary, 0.13);
        let text = r.with_min_x(r.left() + 52.0);
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(text), |ui| {
            row(ui, "Can't find your device?", "See the usual causes", 224.0, |ui| {
                if ui.add(m3_tonal_button("Causes", vec2(88.0, 34.0), true)).clicked() {
                    acts.push(Act::Tell(
                        "Common causes".into(),
                        "1. The device is switched off.\n\n\
                         2. It is not in pairing mode.\n\n\
                         3. Bluetooth is off in Windows, or apps may not use it. See Settings > Privacy & security > Bluetooth.\n\n\
                         4. This PC's Bluetooth chip has no Bluetooth Low Energy support."
                            .into(),
                    ));
                }
                if missing && ui.add(m3_tonal_button("Check device", vec2(116.0, 34.0), true)).clicked() {
                    acts.push(Act::Pane(Pane::Check(Check::default())));
                }
            });
        });
    });
}

/// A found device on its own disc of light. Returns true when clicked.
fn spot(ui: &mut Ui, r: Rect, key: &str, m: &Model, d: &Found, name: &str, busy: bool) -> bool {
    const DISC: f32 = 88.0;
    let p = palette();
    let resp = ui.interact(r.shrink(8.0), ui.id().with(("found", key)), Sense::click());
    hand_on_hover(&resp);
    let now = ui.input(|i| i.time);
    let since = ui.data_mut(|x| *x.get_temp_mut_or_insert_with(resp.id.with("since"), || now));
    let age = ((now - since) as f32 / 0.45).clamp(0.0, 1.0);
    let show = 1.0 - (1.0 - age).powi(3);
    if age < 1.0 {
        ui.ctx().request_repaint();
    }
    let h = ui.ctx().animate_bool_with_time(resp.id.with("hov"), resp.hovered() || busy, 0.14);
    let c = pos2(r.center().x, r.top() + 114.0);
    ui.scope(|ui| {
        ui.set_opacity(show);
        radar(ui, c, DISC, 112.0);
        let disc = DISC * (0.86 + 0.14 * show);
        let tint = |t: f32| color_lerp(p.surface_container, p.primary, t);
        ui.painter().circle(c, disc, tint(0.10 + 0.05 * h), Stroke::new(1.0 + h, tint(0.3 + 0.5 * h)));
        if busy {
            let a = (now as f32 * 0.9).fract() * TAU;
            arc(ui.painter(), c, disc, a, a + 1.4, Stroke::new(3.5_f32, p.primary));
        }
        art::figure(ui.painter(), Art::Device(m, key, Side::Whole), Rect::from_center_size(c, vec2(166.0, 130.0)), p);
        let line = |y: f32, h: f32| Rect::from_center_size(pos2(r.center().x, r.top() + y), vec2(r.width() - 20.0, h));
        text_in(ui, line(236.0, 22.0), name, font_bold(16.0), p.on_surface);
        let state = if d.active { "Ready to connect" } else { "Nearby" };
        text_in(ui, line(256.0, 16.0), state, font_regular(12.0), p.on_surface_variant);
        let b = Rect::from_center_size(line(288.0, 0.0).center(), vec2(136.0, 36.0));
        let (fill, fg) = if busy {
            (p.primary_container, p.on_primary_container)
        } else {
            (color_lerp(p.primary, p.on_surface, h * 0.12), p.on_primary)
        };
        ui.painter().rect_filled(b, 18.0, fill);
        text_in(ui, b, if busy { "Cancel" } else { "Connect" }, font_medium(13.0), fg);
    });
    resp.clicked()
}

/// Rings that spread from `from` to `to` points and fade while searching.
fn radar(ui: &Ui, c: egui::Pos2, from: f32, to: f32) {
    let p = palette();
    let t = ui.input(|i| i.time) as f32;
    for i in 0..3 {
        let k = (t * 0.3 + i as f32 / 3.0).fract();
        let col = color_lerp(p.surface_container, p.primary, 0.5 * (1.0 - k) * (k * 8.0).min(1.0));
        ui.painter().circle_stroke(c, from + (to - from) * k, Stroke::new(1.6_f32, col));
    }
    // Animated only while someone may be looking.
    if ui.input(|i| i.viewport().focused.unwrap_or(true)) {
        ui.ctx().request_repaint_after(Duration::from_millis(33));
    }
}

/// Compares what is in range with the device the user is looking for.
pub fn examine(nearby: &[Found], mac: u64, model: &str) -> Verdict {
    let heard = |d: &&Found| d.ble_mac.is_some();
    if let Some(d) = nearby.iter().filter(heard).find(|d| d.bt_mac == Some(mac)) {
        return match d.model {
            Some(m) if m != model => Verdict::OtherModel(m),
            _ => Verdict::Match(d.clone()),
        };
    }
    if nearby.iter().filter(heard).any(|d| d.model == Some(model)) {
        Verdict::OtherAddress
    } else {
        Verdict::Nothing
    }
}

fn check(ui: &mut Ui, v: &View, c: &mut Check, acts: &Acts) {
    let p = palette();
    let mut list: Vec<&Model> = models().iter().filter(|m| m.supported() && !m.generic && m.id != "RS_COMMON").collect();
    list.sort_by_key(|m| m.title().to_lowercase());
    let names: Vec<String> = list.iter().map(|m| m.title()).collect();
    if v.audio.len() == 1 {
        c.mac = v.audio[0].bt_mac;
    }
    let step = |ui: &mut Ui, n: &str, text: &str| {
        ui.label(medium_text(n, 11.6, p.primary));
        ui.label(medium_text(text, 13.0, p.on_surface));
        ui.add_space(6.0);
    };
    card(ui, |ui| {
        top_bar(ui, "Device check", "Finds out why a connected device is not in the list", Pane::Add, acts);
        ui.add_space(12.0);
        step(ui, "Step 1", "The device Windows is connected to");
        let audio: Vec<&str> = v.audio.iter().map(|a| a.name.as_str()).collect();
        if audio.is_empty() {
            ui.label(body_text("Connect it in Windows Bluetooth settings first.", 12.2, p.warning));
        } else {
            let sel = v.audio.iter().position(|a| a.bt_mac == c.mac);
            if let Some(i) = dropdown(ui, "audio", &audio, sel, "Choose the device", 280.0) {
                (c.mac, c.result) = (v.audio[i].bt_mac, None);
            }
        }
        ui.add_space(10.0);
        separator(ui);
        ui.add_space(8.0);
        step(ui, "Step 2", "Its model");
        if let Some(i) = dropdown(ui, "model", &names, c.model, "Choose the model", 280.0) {
            (c.model, c.result) = (Some(i), None);
        }
        ui.add_space(10.0);
        separator(ui);
        ui.add_space(8.0);
        step(ui, "Step 3", "Look for its signal");
        let running = c.since.is_some();
        let ready = c.mac.is_some() && c.model.is_some() && !running;
        let label = if running { "Searching…" } else { "Start" };
        if ui.add(m3_filled_button(label, vec2(120.0, 34.0), ready)).clicked() {
            (c.since, c.result) = (Some(Instant::now()), None);
            acts.push(Act::Rescan);
        }
        ui.add_space(4.0);
    });
    if let (Some(since), Some(mac), Some(model)) = (c.since, c.mac, c.model.map(|i| list[i])) {
        let near: Vec<Found> = v.nearby.iter().map(|x| x.0.clone()).collect();
        let now = examine(&near, mac, &model.id);
        if matches!(now, Verdict::Match(_)) || since.elapsed() >= DETECT {
            (c.since, c.result) = (None, Some(now));
        }
        ui.ctx().request_repaint_after(Duration::from_millis(200));
    }
    let Some(result) = &c.result else { return };
    let (title, text) = match result {
        Verdict::Match(_) => ("Found it", "The device is in range and can be connected."),
        Verdict::OtherAddress => (
            "Same model, different address",
            "Make sure this is your device. If it is, check that the left and right earphones are paired with each other.",
        ),
        Verdict::OtherModel(_) => ("Same address, different model", "This device is not the model you chose."),
        Verdict::Nothing => (
            "Nothing similar found",
            "Switch the device on, close ROSELINK on other devices, then try again.",
        ),
    };
    card(ui, |ui| {
        section(ui, Icon::Info, title, text);
        if let Verdict::Match(d) = result {
            if ui.add(m3_filled_button("Connect", vec2(120.0, 34.0), v.connecting.is_none())).clicked() {
                if let Some(m) = d.model.and_then(by_id) {
                    acts.push(Act::Connect(d.clone(), m));
                }
            }
        }
        if let Some(m) = matches!(result, Verdict::OtherModel(_)).then_some(result).and_then(|r| match r {
            Verdict::OtherModel(id) => by_id(id),
            _ => None,
        }) {
            fact(ui, "Its model", &m.title());
        }
    });
}

/// What to try after a failed connection.
pub fn help(kind: Kind) -> &'static str {
    match kind {
        Kind::Mic => {
            "1. Make sure the receiver is on and not connected to a phone or to ROSELINK.\n\n\
             2. Hold the receiver's knob for more than 3 seconds until the blue light flashes, then connect it in Windows Bluetooth settings.\n\n\
             3. Restart the receiver and this app."
        }
        Kind::Speaker => {
            "1. Make sure the device is on and in pairing mode.\n\n\
             2. Make sure ROSELINK is not using it, on this PC or another device.\n\n\
             3. Restart the device and this app."
        }
        _ => {
            "1. Make sure the device is on. To pair earphones, put them in the case and hold the button for 3 seconds.\n\n\
             2. Make sure ROSELINK is not using it, on this PC or another device.\n\n\
             3. Restart the device and this app."
        }
    }
}

/// Sound and Controls without a device.
pub fn empty(ui: &mut Ui) {
    let p = palette();
    card(ui, |ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(34.0);
            let (r, _) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::hover());
            chip_icon(ui, Icon::Device(Kind::Head), r.center(), 64.0, p.on_surface_variant, 0.1);
            ui.add_space(10.0);
            ui.label(display_text("No device connected", 16.0, p.on_surface));
            ui.label(body_text(
                "Connect one on the Device page. Its settings then appear here.",
                12.4,
                p.on_surface_variant,
            ));
            ui.add_space(34.0);
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_check() {
        let d = |mac, ble, model| Found {
            name: "x".into(),
            model: Some(model),
            bt_mac: Some(mac),
            ble_mac: ble,
            paired: true,
            active: true,
        };
        let near = [d(5, Some(50), "MOKA"), d(6, None, "ASTROX")];
        assert_eq!(examine(&near, 5, "MOKA"), Verdict::Match(near[0].clone()));
        assert_eq!(examine(&near, 5, "ASTROX"), Verdict::OtherModel("MOKA"));
        assert_eq!(examine(&near, 7, "MOKA"), Verdict::OtherAddress);
        // Known to Windows, but it sends nothing.
        assert_eq!(examine(&near, 6, "ASTROX"), Verdict::Nothing);
    }
}
