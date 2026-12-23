//! Paired device list and Bluetooth LE listening.

use std::mem::{size_of, zeroed};
use std::time::{Duration, Instant};

use windows::Devices::Bluetooth::Advertisement::{
    BluetoothLEAdvertisementReceivedEventArgs, BluetoothLEAdvertisementWatcher,
    BluetoothLEAdvertisementWatcherStatus, BluetoothLEScanningMode,
};
use windows::Foundation::TypedEventHandler;
use windows::Storage::Streams::DataReader;
use windows_sys::Win32::Devices::Bluetooth::{
    BluetoothFindDeviceClose, BluetoothFindFirstDevice, BluetoothFindFirstRadio,
    BluetoothFindNextDevice, BluetoothFindRadioClose, BLUETOOTH_DEVICE_INFO,
    BLUETOOTH_DEVICE_SEARCH_PARAMS, BLUETOOTH_FIND_RADIO_PARAMS,
};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};

use super::{Found, Heard, ScanHandle, Waker};
use crate::model::{match_advert, match_name};

pub fn start(scan: ScanHandle, wake: Waker) {
    std::thread::spawn(move || {
        let mut watcher: Option<BluetoothLEAdvertisementWatcher> = None;
        loop {
            if scan.take_restart() {
                if let Some(w) = watcher.take() {
                    let _ = w.Stop();
                }
            }
            let radio = radio_present();
            let list = if radio { paired() } else { Vec::new() };
            if scan.set_paired(radio, list) {
                wake();
            }
            let running = watcher.as_ref().is_some_and(|w| {
                matches!(
                    w.Status(),
                    Ok(BluetoothLEAdvertisementWatcherStatus::Started
                        | BluetoothLEAdvertisementWatcherStatus::Created)
                )
            });
            if radio && !running && !scan.paused() {
                watcher = listen(scan.clone(), wake.clone()).ok();
            } else if scan.paused() {
                if let Some(w) = watcher.take() {
                    let _ = w.Stop();
                }
            }
            std::thread::sleep(Duration::from_millis(if scan.paused() { 5000 } else { 2000 }));
        }
    });
}

fn radio_present() -> bool {
    unsafe {
        let p = BLUETOOTH_FIND_RADIO_PARAMS { dwSize: size_of::<BLUETOOTH_FIND_RADIO_PARAMS>() as u32 };
        let mut radio: HANDLE = zeroed();
        let find = BluetoothFindFirstRadio(&p, &mut radio);
        if find.is_null() {
            return false;
        }
        CloseHandle(radio);
        BluetoothFindRadioClose(find);
        true
    }
}

/// Remembered devices, without starting an inquiry.
pub fn paired() -> Vec<Found> {
    let mut out = Vec::new();
    unsafe {
        let mut p: BLUETOOTH_DEVICE_SEARCH_PARAMS = zeroed();
        p.dwSize = size_of::<BLUETOOTH_DEVICE_SEARCH_PARAMS>() as u32;
        p.fReturnAuthenticated = 1;
        p.fReturnRemembered = 1;
        p.fReturnConnected = 1;
        let mut d: BLUETOOTH_DEVICE_INFO = zeroed();
        d.dwSize = size_of::<BLUETOOTH_DEVICE_INFO>() as u32;
        let find = BluetoothFindFirstDevice(&p, &mut d);
        if find.is_null() {
            return out;
        }
        loop {
            let end = d.szName.iter().position(|c| *c == 0).unwrap_or(d.szName.len());
            let name = String::from_utf16_lossy(&d.szName[..end]);
            // Major device class 4 is audio; 0 means the class is not known yet.
            let major = d.ulClassofDevice >> 8 & 0x1F;
            if major == 4 || crate::model::looks_like_rose(&name) {
                out.push(Found {
                    model: match_name(&name).map(|m| m.id.as_str()),
                    name,
                    bt_mac: Some(d.Address.Anonymous.ullLong & 0xFFFF_FFFF_FFFF),
                    ble_mac: None,
                    paired: d.fAuthenticated != 0 || d.fRemembered != 0,
                    active: d.fConnected != 0,
                });
            }
            if BluetoothFindNextDevice(find, &mut d) == 0 {
                break;
            }
        }
        BluetoothFindDeviceClose(find);
    }
    out
}

fn listen(scan: ScanHandle, wake: Waker) -> windows::core::Result<BluetoothLEAdvertisementWatcher> {
    let w = BluetoothLEAdvertisementWatcher::new()?;
    w.SetScanningMode(BluetoothLEScanningMode::Active)?;
    w.Received(&TypedEventHandler::new(
        move |_, args: &Option<BluetoothLEAdvertisementReceivedEventArgs>| {
            let Some(a) = args else { return Ok(()) };
            let adv = a.Advertisement()?;
            let mut data = Vec::new();
            for m in adv.ManufacturerData()? {
                data.extend(m.CompanyId()?.to_le_bytes());
                let buf = m.Data()?;
                let mut b = vec![0u8; buf.Length()? as usize];
                DataReader::FromBuffer(&buf)?.ReadBytes(&mut b)?;
                data.extend(b);
            }
            if let Some(hit) = match_advert(&data) {
                let new = scan.heard(Heard {
                    ble_mac: a.BluetoothAddress()?,
                    bt_mac: hit.bt_mac,
                    model: hit.model,
                    name: adv.LocalName()?.to_string(),
                    at: Instant::now(),
                });
                if new {
                    wake();
                }
            }
            Ok(())
        },
    ))?;
    w.Start()?;
    Ok(w)
}
