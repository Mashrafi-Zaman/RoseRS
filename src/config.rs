//! Settings kept between runs, in `%APPDATA%\RoseRS\config.json`.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ThemeMode {
    Light,
    Dark,
    #[default]
    System,
}

/// A device the user added.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Saved {
    pub model: String,
    pub name: String,
    #[serde(default)]
    pub bt_mac: Option<u64>,
    #[serde(default)]
    pub ble_mac: Option<u64>,
}

impl Saved {
    /// The address everything about the device is stored under.
    pub fn key(&self) -> String {
        self.bt_mac.or(self.ble_mac).map(crate::link::mac_text).unwrap_or_default()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EqPreset {
    pub name: String,
    pub bands: [i8; 10],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub theme_mode: ThemeMode,
    /// Popup with the battery level when a device connects while the app is open.
    pub popup: bool,
    /// The same while the app is closed. None in settings from before 1.3.3.
    popup_away: Option<bool>,
    /// How versions before 1.3.3 kept that: it only counted while `popup` was on.
    #[serde(skip_serializing)]
    popup_closed: bool,
    /// Colour of the product picture, per Bluetooth address.
    pub colors: BTreeMap<String, String>,
    /// Devices that may use noise cancelling with one earphone.
    pub single_anc: BTreeSet<String>,
    /// Names given by the user, per Bluetooth address.
    pub names: BTreeMap<String, String>,
    /// Window size in points.
    pub window: Option<[f32; 2]>,
    /// Added devices, the last used one first.
    pub devices: Vec<Saved>,
    /// Where version 1.0.0 kept its only device.
    #[serde(skip_serializing)]
    last: Option<Saved>,
    pub eq_presets: Vec<EqPreset>,
    /// Last measured charging case level, per Bluetooth address.
    pub cases: BTreeMap<String, u8>,
    /// When that level was measured, as text.
    pub case_times: BTreeMap<String, String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            theme_mode: ThemeMode::System,
            popup: true,
            popup_away: None,
            popup_closed: true,
            colors: BTreeMap::new(),
            single_anc: BTreeSet::new(),
            names: BTreeMap::new(),
            window: None,
            devices: Vec::new(),
            last: None,
            eq_presets: Vec::new(),
            cases: BTreeMap::new(),
            case_times: BTreeMap::new(),
        }
    }
}

fn path() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("RoseRS").join("config.json"))
}

impl Config {
    /// The popup is wanted while the app is closed.
    pub fn watches(&self) -> bool {
        self.popup_away.unwrap_or(self.popup && self.popup_closed)
    }

    pub fn set_watches(&mut self, on: bool) {
        self.popup_away = Some(on);
    }

    pub fn load() -> Config {
        let Some(p) = path() else { return Config::default().migrate() };
        let read = |p: &PathBuf| {
            serde_json::from_slice::<Config>(&std::fs::read(p).ok()?).ok()
        };
        read(&p)
            .or_else(|| read(&p.with_extension("backup.json")))
            .unwrap_or_default()
            .migrate()
    }

    /// Changes whenever the settings were saved.
    pub fn stamp() -> Option<std::time::SystemTime> {
        path()?.metadata().ok()?.modified().ok()
    }

    fn migrate(mut self) -> Config {
        if self.devices.is_empty() {
            self.devices.extend(self.last.take());
        }
        // Fixed here, so that switching one popup never changes the other.
        self.popup_away = Some(self.watches());
        self
    }

    /// Puts a device first in the list of added ones.
    pub fn remember(&mut self, d: &Saved) {
        self.devices.retain(|x| x.key() != d.key());
        self.devices.insert(0, d.clone());
    }

    /// Deletes a device and everything stored about it.
    pub fn forget(&mut self, key: &str) {
        self.devices.retain(|x| x.key() != key);
        self.names.remove(key);
        self.colors.remove(key);
        self.cases.remove(key);
        self.case_times.remove(key);
        self.single_anc.remove(key);
    }

    pub fn save(&self) {
        let (Some(p), Ok(json)) = (path(), serde_json::to_vec_pretty(self)) else { return };
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        for target in [p.clone(), p.with_extension("backup.json")] {
            let tmp = target.with_extension("tmp");
            let write = || -> std::io::Result<()> {
                let mut f = std::fs::File::create(&tmp)?;
                f.write_all(&json)?;
                f.sync_all()?;
                std::fs::rename(&tmp, &target)
            };
            let _ = write();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_files_keep_defaults() {
        let c: Config = serde_json::from_str(r#"{"theme_mode":"Dark","auto_connect":true}"#).unwrap();
        assert_eq!(c.theme_mode, ThemeMode::Dark);
        assert!(c.popup && c.devices.is_empty());
    }

    #[test]
    fn popups_are_independent() {
        let load = |s: &str| serde_json::from_str::<Config>(s).unwrap().migrate();
        // What older versions really did stays as it was.
        for (popup, closed, away) in [(true, true, true), (true, false, false), (false, true, false), (false, false, false)] {
            let c = load(&format!(r#"{{"popup":{popup},"popup_closed":{closed}}}"#));
            assert_eq!((c.popup, c.watches()), (popup, away));
        }
        for (open, away) in [(true, true), (true, false), (false, true), (false, false)] {
            let mut c = load("{}");
            assert!(c.popup && c.watches());
            c.set_watches(away);
            c.popup = open;
            let c = load(&serde_json::to_string(&c).unwrap());
            assert_eq!((c.popup, c.watches()), (open, away));
        }
    }

    #[test]
    fn device_list() {
        let old = r#"{"last":{"model":"MOKA","name":"A","bt_mac":1}}"#;
        let mut c = serde_json::from_str::<Config>(old).unwrap().migrate();
        assert_eq!(c.devices.len(), 1);
        let b = Saved { model: "ASTROX".into(), name: "B".into(), bt_mac: Some(2), ble_mac: None };
        c.remember(&b);
        c.remember(&c.devices[1].clone());
        assert_eq!(c.devices.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["A", "B"]);
        c.names.insert(b.key(), "Mine".into());
        c.forget(&b.key());
        assert!(c.devices.len() == 1 && c.names.is_empty());
    }
}
