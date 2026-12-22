//! Settings kept between runs, in `%APPDATA%\RoseRS\config.json`.

use std::collections::BTreeMap;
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

/// The device to connect to again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Saved {
    pub model: String,
    pub name: String,
    #[serde(default)]
    pub bt_mac: Option<u64>,
    #[serde(default)]
    pub ble_mac: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EqPreset {
    pub name: String,
    pub bands: [i8; 10],
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub theme_mode: ThemeMode,
    pub auto_connect: bool,
    pub low_battery: bool,
    pub last: Option<Saved>,
    /// Model chosen by hand, per Bluetooth address.
    pub models: BTreeMap<String, String>,
    pub eq_presets: Vec<EqPreset>,
    /// Last measured charging case level, per Bluetooth address.
    pub cases: BTreeMap<String, u8>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            theme_mode: ThemeMode::System,
            auto_connect: true,
            low_battery: true,
            last: None,
            models: BTreeMap::new(),
            eq_presets: Vec::new(),
            cases: BTreeMap::new(),
        }
    }
}

fn path() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("RoseRS").join("config.json"))
}

impl Config {
    pub fn load() -> Config {
        let Some(p) = path() else { return Config::default() };
        let read = |p: &PathBuf| {
            serde_json::from_slice::<Config>(&std::fs::read(p).ok()?).ok()
        };
        read(&p).or_else(|| read(&p.with_extension("backup.json"))).unwrap_or_default()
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
        let c: Config = serde_json::from_str(r#"{"theme_mode":"Dark"}"#).unwrap();
        assert_eq!(c.theme_mode, ThemeMode::Dark);
        assert!(c.auto_connect && c.low_battery && c.last.is_none());
    }
}
