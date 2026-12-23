//! Finding devices and talking to them.

#[cfg(windows)]
mod ble;
#[cfg(debug_assertions)]
mod sample;
#[cfg(windows)]
mod spp;
#[cfg(windows)]
mod win;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::model::{Model, Proto};
use crate::proto::{Clock, Cmd, Event, Wire};

/// A device the user could connect to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub name: String,
    pub model: Option<&'static str>,
    pub bt_mac: Option<u64>,
    pub ble_mac: Option<u64>,
    pub paired: bool,
    /// Windows reports an active Bluetooth connection.
    pub active: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Via {
    Spp,
    Ble,
}

impl Via {
    pub const fn label(self) -> &'static str {
        match self {
            Via::Spp => "Bluetooth",
            Via::Ble => "Bluetooth LE",
        }
    }
}

#[derive(Debug, Clone)]
pub enum Msg {
    Open(Via),
    Event(Event),
    /// A step worth noting in the diagnostic log.
    Note(#[allow(dead_code)] String),
    /// Sequence number of a frame that carries a change made by the user.
    Sent(u8),
    /// The link ended or could not be opened.
    Closed(String),
}

/// Addresses of the devices Windows is connected to.
pub fn active_devices() -> Vec<u64> {
    #[cfg(windows)]
    return win::paired().into_iter().filter(|d| d.active).filter_map(|d| d.bt_mac).collect();
    #[cfg(not(windows))]
    Vec::new()
}

/// Lets background threads wake the window.
pub type Waker = Arc<dyn Fn() + Send + Sync>;

pub fn mac_text(m: u64) -> String {
    let b = m.to_be_bytes();
    b[2..].iter().map(|x| format!("{x:02X}")).collect::<Vec<_>>().join(":")
}

pub struct Target {
    pub model: &'static Model,
    pub bt_mac: Option<u64>,
    pub ble_mac: Option<u64>,
    pub paired: bool,
}

/// An open or opening connection. Dropping it closes the link.
pub struct Link {
    tx: Sender<Cmd>,
    pub rx: Receiver<Msg>,
    stop: Arc<AtomicBool>,
}

impl Link {
    fn start(run: impl FnOnce(Sender<Cmd>, Receiver<Cmd>, &Out, &Arc<AtomicBool>) -> String + Send + 'static, wake: Waker) -> Link {
        let (tx, cmd_rx) = channel();
        let (msg_tx, rx) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let out = Out { tx: msg_tx, wake };
        let (cmd_tx, flag) = (tx.clone(), stop.clone());
        std::thread::spawn(move || {
            let end = run(cmd_tx, cmd_rx, &out, &flag);
            out.send(Msg::Closed(end));
        });
        Link { tx, rx, stop }
    }

    pub fn open(target: Target, scan: ScanHandle, wake: Waker) -> Link {
        Self::start(move |tx, rx, out, stop| run(target, scan, tx, rx, out, stop), wake)
    }

    /// Pretend device for development builds.
    #[cfg(debug_assertions)]
    pub fn sample(model: &'static Model, wake: Waker) -> Link {
        Self::start(move |_, rx, out, stop| sample::run(model, rx, out, stop), wake)
    }

    pub fn send(&self, cmd: Cmd) {
        let _ = self.tx.send(cmd);
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        // Wakes the writer so it notices the flag at once.
        let _ = self.tx.send(Cmd::PollBattery);
    }
}

#[derive(Clone)]
pub(crate) struct Out {
    tx: Sender<Msg>,
    wake: Waker,
}

impl Out {
    pub fn send(&self, m: Msg) {
        if self.tx.send(m).is_ok() {
            (self.wake)();
        }
    }
}

/// A byte pipe to the device.
pub(crate) trait Pipe: Send {
    fn write(&mut self, data: &[u8]) -> Result<(), String>;
    fn close(&mut self);
}

type OnData = Box<dyn FnMut(Option<&[u8]>) + Send>;

/// Pause between two frames; the devices drop commands that arrive back to back.
const GAP: Duration = Duration::from_millis(45);
const BATTERY_POLL: Duration = Duration::from_secs(60);

fn run(
    target: Target,
    scan: ScanHandle,
    cmd_tx: Sender<Cmd>,
    cmd_rx: Receiver<Cmd>,
    out: &Out,
    stop: &Arc<AtomicBool>,
) -> String {
    let lost = Arc::new(AtomicBool::new(false));
    // The link only counts as open once the device has answered.
    let heard = Arc::new(AtomicBool::new(false));
    // Reports are parsed on the transport's own thread.
    let on_data = || -> OnData {
        let (out, lost, cmd_tx) = (out.clone(), lost.clone(), cmd_tx.clone());
        let heard = heard.clone();
        let mut wire = Wire::new(target.model);
        let mut last = Instant::now();
        Box::new(move |data| match data {
            Some(d) => {
                if last.elapsed() > Duration::from_millis(700) {
                    wire.drop_partial();
                }
                last = Instant::now();
                for ev in wire.feed(d) {
                    heard.store(true, Ordering::Relaxed);
                    if ev == Event::TimeRequest {
                        let _ = cmd_tx.send(Cmd::SyncTime);
                    } else {
                        out.send(Msg::Event(ev));
                    }
                }
            }
            None => {
                lost.store(true, Ordering::Relaxed);
                let _ = cmd_tx.send(Cmd::PollBattery);
            }
        })
    };

    // Try each way of reaching the device until one gets an answer.
    let mut error = String::new();
    let mut routes = routes(&target, &scan, stop).into_iter();
    let (mut pipe, mut wire, mut again) = loop {
        let Some(route) = routes.next() else {
            return if error.is_empty() { "The device could not be found nearby".into() } else { error };
        };
        if stop.load(Ordering::Relaxed) {
            return String::new();
        }
        lost.store(false, Ordering::Relaxed);
        let via = route.via();
        let mut fail = |e: String| {
            out.send(Msg::Note(format!("{}: {e}", via.label())));
            // The first reason is the most telling one.
            if error.is_empty() {
                error = e;
            }
        };
        let mut pipe = match open_route(&route, target.model.proto, on_data()) {
            Ok(p) => p,
            Err(e) => {
                fail(e);
                continue;
            }
        };
        let mut wire = Wire::new(target.model);
        // The device needs a moment after the channel opens before it answers.
        std::thread::sleep(Duration::from_millis(120));
        let mut asked = 0;
        let start = Instant::now();
        while !heard.load(Ordering::Relaxed)
            && !stop.load(Ordering::Relaxed)
            && !lost.load(Ordering::Relaxed)
            && start.elapsed() < Duration::from_millis(4500)
        {
            if start.elapsed() >= Duration::from_millis(1500 * asked) {
                asked += 1;
                for f in wire.encode(&Cmd::Refresh, clock()) {
                    if pipe.write(&f).is_err() {
                        break;
                    }
                    std::thread::sleep(GAP);
                }
            }
            std::thread::sleep(Duration::from_millis(40));
        }
        if heard.load(Ordering::Relaxed) {
            out.send(Msg::Open(via));
            break (pipe, wire, Some(Instant::now() + Duration::from_millis(900)));
        }
        pipe.close();
        fail("The device does not answer. Close the ROSELINK app here and on your phone, then try again.".into());
    };
    if stop.load(Ordering::Relaxed) {
        pipe.close();
        return String::new();
    }

    let mut send = |cmd: &Cmd| -> Result<(), String> {
        let quiet = matches!(cmd, Cmd::Refresh | Cmd::PollBattery | Cmd::SyncTime);
        for f in wire.encode(cmd, clock()) {
            if !quiet && target.model.proto == Proto::V2 {
                out.send(Msg::Sent(f[1]));
            }
            pipe.write(&f)?;
            std::thread::sleep(GAP);
        }
        Ok(())
    };
    let mut result = Ok(());
    let mut last_poll = Instant::now();
    let reason = loop {
        if let Err(e) = result {
            break e;
        }
        if stop.load(Ordering::Relaxed) {
            break String::new();
        }
        if lost.load(Ordering::Relaxed) {
            break "The device closed the connection".into();
        }
        let wait = again
            .map(|t| t.saturating_duration_since(Instant::now()))
            .unwrap_or(BATTERY_POLL.saturating_sub(last_poll.elapsed()));
        result = match cmd_rx.recv_timeout(wait) {
            Ok(Cmd::PollBattery)
                if stop.load(Ordering::Relaxed) || lost.load(Ordering::Relaxed) =>
            {
                Ok(())
            }
            Ok(cmd) => send(&cmd),
            Err(RecvTimeoutError::Timeout) => {
                // Some models only answer completely when asked a second time.
                if again.take().is_some() {
                    send(&Cmd::Refresh)
                } else {
                    last_poll = Instant::now();
                    send(&Cmd::PollBattery)
                }
            }
            Err(RecvTimeoutError::Disconnected) => break String::new(),
        };
    };
    pipe.close();
    reason
}

/// One way to reach a device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Route {
    Spp(u64),
    Ble(u64),
}

impl Route {
    fn via(self) -> Via {
        match self {
            Route::Spp(_) => Via::Spp,
            Route::Ble(_) => Via::Ble,
        }
    }
}

/// The serial channel first where the model has one, then Bluetooth LE.
fn routes(t: &Target, scan: &ScanHandle, stop: &AtomicBool) -> Vec<Route> {
    let mut out = Vec::new();
    let spp = t.bt_mac.filter(|_| t.model.spp).map(Route::Spp);
    if t.paired {
        out.extend(spp);
    }
    // The LE address is only known once the device has been heard advertising.
    let deadline = Instant::now() + Duration::from_secs(if t.model.spp { 0 } else { 8 });
    let mut ble = t.ble_mac.or_else(|| scan.ble_for(t.bt_mac, &t.model.id));
    while ble.is_none() && Instant::now() < deadline && !stop.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(150));
        ble = scan.ble_for(t.bt_mac, &t.model.id);
    }
    // Many models use one address for both.
    out.extend(ble.or(t.bt_mac).map(Route::Ble));
    if !t.paired {
        out.extend(spp);
    }
    out
}

#[cfg(windows)]
fn open_route(r: &Route, proto: Proto, on_data: OnData) -> Result<Box<dyn Pipe>, String> {
    Ok(match *r {
        Route::Spp(a) => Box::new(spp::open(a, on_data)?),
        Route::Ble(a) => Box::new(ble::open(a, proto, on_data)?),
    })
}

#[cfg(not(windows))]
fn open_route(_: &Route, _: Proto, _: OnData) -> Result<Box<dyn Pipe>, String> {
    Err("Bluetooth is only available on Windows".into())
}

/// First 32 bits of the service, write and notify identifiers per protocol.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn ble_ids(p: Proto) -> (u32, u32, u32) {
    match p {
        Proto::F8 | Proto::Explorer => (0xFDB3, 0xFF16, 0xFF17),
        Proto::Zt231 | Proto::Zt229 | Proto::Zt219 => (0x011B_F5DA, 0x7777, 0x8888),
        _ => (0x00FE, 0x00F1, 0x00F2),
    }
}

#[cfg(windows)]
pub fn clock() -> Clock {
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    let t = unsafe {
        let mut t = std::mem::zeroed();
        GetLocalTime(&mut t);
        t
    };
    Clock {
        year: t.wYear,
        month: t.wMonth as u8,
        day: t.wDay as u8,
        hour: t.wHour as u8,
        minute: t.wMinute as u8,
        second: t.wSecond as u8,
    }
}

#[cfg(not(windows))]
pub fn clock() -> Clock {
    Clock { year: 2026, month: 1, day: 1, hour: 0, minute: 0, second: 0 }
}

/// Seconds since midnight, with the fraction.
pub fn day_seconds() -> f64 {
    #[cfg(windows)]
    let ms = unsafe {
        let mut t = std::mem::zeroed();
        windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t);
        t.wMilliseconds
    };
    #[cfg(not(windows))]
    let ms = 0u16;
    let c = clock();
    f64::from(c.hour) * 3600.0 + f64::from(c.minute) * 60.0 + f64::from(c.second) + f64::from(ms) / 1000.0
}

/// Everything heard from the radio so far, shared with the scanning thread.
#[derive(Clone, Default)]
pub struct ScanHandle(Arc<Mutex<ScanState>>);

#[derive(Default)]
struct ScanState {
    paired: Vec<Found>,
    heard: Vec<Heard>,
    radio: Option<bool>,
    /// Listening disturbs the sound, so it stops while a device is connected.
    paused: bool,
    /// Start listening afresh.
    restart: bool,
}

#[derive(Debug, Clone)]
struct Heard {
    ble_mac: u64,
    bt_mac: Option<u64>,
    model: &'static str,
    name: String,
    at: Instant,
}

const FORGET: Duration = Duration::from_secs(20);

impl ScanHandle {
    /// Starts looking for devices; stops with the program.
    pub fn start(wake: Waker) -> ScanHandle {
        let h = ScanHandle::default();
        #[cfg(windows)]
        win::start(h.clone(), wake);
        #[cfg(not(windows))]
        {
            let _ = wake;
            // Sample list for looking at the connect page while developing.
            if std::env::var_os("ROSE_SAMPLE").is_some() {
                let f = |name: &str, mac, active| Found {
                    name: name.into(),
                    model: crate::model::match_name(name).map(|m| m.id.as_str()),
                    bt_mac: Some(mac),
                    ble_mac: None,
                    paired: true,
                    active,
                };
                h.set_paired(true, vec![f("CERAMICS-MK2", 1, true), f("ROSE CAMBRIAN", 2, true), f("Soundbar", 3, true)]);
            }
        }
        h
    }

    /// None until known, then whether a Bluetooth radio is switched on.
    pub fn radio(&self) -> Option<bool> {
        self.0.lock().unwrap().radio
    }

    pub fn pause(&self, on: bool) {
        self.0.lock().unwrap().paused = on;
    }

    #[cfg_attr(not(windows), allow(dead_code))]
    fn paused(&self) -> bool {
        self.0.lock().unwrap().paused
    }

    /// Forgets what was heard and listens again.
    pub fn rescan(&self) {
        let mut s = self.0.lock().unwrap();
        s.heard.clear();
        s.restart = true;
    }

    #[cfg_attr(not(windows), allow(dead_code))]
    fn take_restart(&self) -> bool {
        std::mem::take(&mut self.0.lock().unwrap().restart)
    }

    fn ble_for(&self, bt: Option<u64>, model: &str) -> Option<u64> {
        let s = self.0.lock().unwrap();
        s.heard
            .iter()
            // One of the same model with another address belongs to somebody else.
            .filter(|h| h.at.elapsed() < FORGET && (h.bt_mac == bt || h.bt_mac.is_none() && h.model == model))
            .max_by_key(|h| h.bt_mac == bt)
            .map(|h| h.ble_mac)
    }

    /// Paired devices joined with the ones heard over Bluetooth LE.
    pub fn devices(&self) -> Vec<Found> {
        let s = self.0.lock().unwrap();
        merge(&s.paired, s.heard.iter().filter(|h| h.at.elapsed() < FORGET))
    }

    #[cfg_attr(not(windows), allow(dead_code))]
    fn set_paired(&self, radio: bool, list: Vec<Found>) -> bool {
        let mut s = self.0.lock().unwrap();
        let changed = s.paired != list || s.radio != Some(radio);
        s.paired = list;
        s.radio = Some(radio);
        s.heard.retain(|h| h.at.elapsed() < FORGET);
        changed
    }

    #[cfg_attr(not(windows), allow(dead_code))]
    fn heard(&self, h: Heard) -> bool {
        let mut s = self.0.lock().unwrap();
        match s.heard.iter_mut().find(|x| x.ble_mac == h.ble_mac) {
            Some(x) => {
                let name = if h.name.is_empty() { std::mem::take(&mut x.name) } else { h.name };
                *x = Heard { name, ..h };
                false
            }
            None => {
                s.heard.push(h);
                true
            }
        }
    }
}

fn merge<'a>(paired: &[Found], heard: impl Iterator<Item = &'a Heard>) -> Vec<Found> {
    let mut out: Vec<Found> = paired.to_vec();
    for h in heard {
        let m = crate::model::by_id(h.model);
        let known = out.iter_mut().find(|f| {
            f.bt_mac.is_some()
                && (f.bt_mac == h.bt_mac
                    || f.bt_mac == Some(h.ble_mac)
                    || (h.bt_mac.is_none() && f.model == Some(h.model)))
        });
        match known {
            Some(f) => {
                f.model = Some(h.model);
                f.ble_mac = Some(h.ble_mac);
            }
            None => out.push(Found {
                name: if h.name.is_empty() {
                    m.map(|m| m.title()).unwrap_or_default()
                } else {
                    h.name.clone()
                },
                model: Some(h.model),
                bt_mac: h.bt_mac,
                ble_mac: Some(h.ble_mac),
                paired: false,
                active: false,
            }),
        }
    }
    // Connected first, then paired, then the rest.
    out.sort_by_key(|f| (!f.active, f.model.is_none(), !f.paired, f.name.to_lowercase()));
    out
}

/// Everything a pretend device of this model reports.
#[cfg(test)]
pub fn sample_reports(m: &Model) -> Vec<Event> {
    sample::initial(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paired(name: &str, mac: u64, model: Option<&'static str>, active: bool) -> Found {
        Found { name: name.into(), model, bt_mac: Some(mac), ble_mac: None, paired: true, active }
    }

    #[test]
    fn heard_devices_join_their_paired_entry() {
        let p = [
            paired("Mouse", 9, None, true),
            paired("My buds", 7, None, true),
        ];
        let h = [
            Heard { ble_mac: 70, bt_mac: Some(7), model: "CERAMICS_MK2", name: String::new(), at: Instant::now() },
            Heard { ble_mac: 80, bt_mac: Some(8), model: "MOKA", name: String::new(), at: Instant::now() },
        ];
        let d = merge(&p, h.iter());
        assert_eq!(d.len(), 3);
        assert_eq!((d[0].name.as_str(), d[0].model, d[0].ble_mac), ("My buds", Some("CERAMICS_MK2"), Some(70)));
        assert_eq!((d[2].name.as_str(), d[2].paired), ("MOKA", false));
    }

    #[test]
    fn route_order() {
        let stop = AtomicBool::new(false);
        let scan = ScanHandle::default();
        let mut t = Target {
            model: crate::model::by_id("CERAMICS_MK2").unwrap(),
            bt_mac: Some(5),
            ble_mac: None,
            paired: true,
        };
        assert_eq!(routes(&t, &scan, &stop), [Route::Spp(5), Route::Ble(5)]);
        t.paired = false;
        t.ble_mac = Some(6);
        assert_eq!(routes(&t, &scan, &stop), [Route::Ble(6), Route::Spp(5)]);
        t.model = crate::model::by_id("CERAMICS").unwrap();
        assert_eq!(routes(&t, &scan, &stop), [Route::Ble(6)]);
    }

    #[test]
    fn another_device_of_the_same_model_is_left_alone() {
        let scan = ScanHandle::default();
        let hear = |ble_mac, bt_mac| {
            scan.heard(Heard { ble_mac, bt_mac, model: "MOKA", name: String::new(), at: Instant::now() });
        };
        hear(80, Some(8));
        assert_eq!(scan.ble_for(Some(7), "MOKA"), None);
        hear(90, None);
        assert_eq!(scan.ble_for(Some(7), "MOKA"), Some(90));
        hear(70, Some(7));
        assert_eq!(scan.ble_for(Some(7), "MOKA"), Some(70));
    }

    #[test]
    fn text() {
        assert_eq!(mac_text(0x0102_0304_0a0b), "01:02:03:04:0A:0B");
    }
}
