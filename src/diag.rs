//! `RoseRS --diagnose [seconds]`: writes what the radio and the first ROSE device report
//! to `RoseRS-diagnose.txt` in the temporary folder. Reads only; changes no setting.

use std::fmt::Write;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::link::{mac_text, Link, Msg, ScanHandle, Target};
use crate::model::by_id;

pub fn run(seconds: u64) -> std::path::PathBuf {
    let mut log = format!("RoseRS {}\n", env!("CARGO_PKG_VERSION"));
    let scan = ScanHandle::start(Arc::new(|| {}));
    std::thread::sleep(Duration::from_secs(6));
    let _ = writeln!(log, "Bluetooth on: {:?}", scan.radio());
    let devices = scan.devices();
    for d in &devices {
        let _ = writeln!(
            log,
            "{} | model {:?} | classic {} | le {} | paired {} | connected {}",
            d.name,
            d.model,
            d.bt_mac.map(mac_text).unwrap_or("-".into()),
            d.ble_mac.map(mac_text).unwrap_or("-".into()),
            d.paired,
            d.active
        );
    }
    let pick = devices.iter().find(|d| d.model.is_some());
    if let Some((d, model)) = pick.and_then(|d| Some((d, by_id(d.model?)?))) {
        let _ = writeln!(log, "Connecting to {} as {}", d.name, model.id);
        let start = Instant::now();
        let link = Link::open(
            Target { model, bt_mac: d.bt_mac, ble_mac: d.ble_mac, paired: d.paired, preview: false },
            scan.clone(),
            Arc::new(|| {}),
        );
        while start.elapsed() < Duration::from_secs(seconds) {
            match link.rx.recv_timeout(Duration::from_millis(200)) {
                Ok(m) => {
                    let _ = writeln!(log, "{:6} ms  {m:?}", start.elapsed().as_millis());
                    if matches!(m, Msg::Closed(_)) {
                        break;
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(_) => break,
            }
        }
    } else {
        log.push_str("No ROSE device found\n");
    }
    let path = std::env::temp_dir().join("RoseRS-diagnose.txt");
    let _ = std::fs::write(&path, log);
    path
}
