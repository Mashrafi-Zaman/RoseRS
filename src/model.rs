//! The device catalogue: which features each supported model has.

use std::sync::OnceLock;

use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Proto {
    V2,
    V1,
    F8,
    Explorer,
    Zt231,
    Zt229,
    Zt219,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Tws,
    Head,
    Speaker,
    Mic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum Slot {
    L,
    R,
    C,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Codec {
    AacSbc,
    Ldac,
    Lhdc,
    Lc3,
    Aptx,
    #[serde(rename = "aptxHD")]
    AptxHd,
    AptxAdaptive,
    LdacLhdc,
    /// Older models list "two devices at once" as one of the codec choices.
    #[serde(rename = "mulDevice")]
    Multi,
}

impl Codec {
    pub fn label(self) -> &'static str {
        match self {
            Codec::AacSbc => "AAC / SBC",
            Codec::Ldac => "LDAC",
            Codec::Lhdc => "LHDC",
            Codec::Lc3 => "LC3",
            Codec::Aptx => "aptX",
            Codec::AptxHd => "aptX HD",
            Codec::AptxAdaptive => "aptX Adaptive",
            Codec::LdacLhdc => "LDAC + LHDC",
            Codec::Multi => "Dual device",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct NoiseSpec {
    pub modes: Vec<String>,
    #[serde(default)]
    pub anc: Vec<u8>,
    #[serde(default)]
    pub trans: Vec<u8>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Preset {
    pub label: String,
    pub idx: u8,
    #[serde(default)]
    pub since: u32,
    /// Measured sound, in dB against HIFI at 1 kHz: evenly spaced on a log scale
    /// from 20.3 Hz to 17 kHz. Empty when nobody measured it.
    #[serde(default)]
    pub curve: Vec<f32>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct EqSpec {
    pub presets: Vec<Preset>,
    #[serde(default)]
    pub custom: bool,
    /// First firmware version with the custom equalizer (0 = every version).
    #[serde(default)]
    pub since: u32,
    #[serde(default)]
    pub game: Vec<Preset>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DingSpec {
    pub off: bool,
    #[serde(default)]
    pub since: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct KeySideSpec {
    /// 0 left, 1 right, 2 and 3 for extra controls.
    pub side: u8,
    pub keys: Vec<u8>,
    #[serde(default)]
    pub label: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Action {
    pub label: String,
    pub v: u8,
}

#[derive(Debug, Clone, Deserialize)]
pub struct KeySpec {
    pub sides: Vec<KeySideSpec>,
    pub actions: Vec<Action>,
    pub switch: bool,
    /// Long press is fixed to this action by the hardware.
    #[serde(default)]
    pub long_action: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Model {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub code: String,
    /// Chinese radio approval number.
    #[serde(default)]
    pub cmiit: Option<String>,
    pub proto: Proto,
    #[serde(default)]
    pub ids: Vec<String>,
    #[serde(default)]
    pub spp: bool,
    pub kind: Kind,
    #[serde(default)]
    pub query: Vec<u8>,
    #[serde(default)]
    pub battery: Vec<Slot>,
    #[serde(default)]
    pub noise: Option<NoiseSpec>,
    #[serde(default)]
    pub eq: Option<EqSpec>,
    /// Number of bass boost steps.
    #[serde(default)]
    pub bass: Option<u8>,
    /// Gain and hearing protection hold the first firmware version that has them.
    #[serde(default)]
    pub gain: Option<u32>,
    #[serde(default)]
    pub hearing: Option<u32>,
    #[serde(default)]
    pub ding: Option<DingSpec>,
    #[serde(default)]
    pub touch: Option<KeySpec>,
    #[serde(default)]
    pub tap: Option<KeySpec>,
    #[serde(default)]
    pub codecs: Vec<Codec>,
    /// Payload sent when adaptive noise cancelling is switched off.
    #[serde(default)]
    pub adaptive: Option<Vec<u8>>,
    #[serde(default)]
    pub adaptive_dynamic: Option<Vec<u8>>,
    #[serde(default)]
    pub limit: bool,
    #[serde(default)]
    pub anc_cycle: bool,
    #[serde(default)]
    pub game: bool,
    #[serde(default)]
    pub dual: bool,
    #[serde(default)]
    pub find: bool,
    #[serde(default)]
    pub language: bool,
    #[serde(default)]
    pub in_ear: bool,
    #[serde(default)]
    pub spatial: bool,
    #[serde(default)]
    pub spatial_switch: bool,
    #[serde(default)]
    pub ear_adaptive: bool,
    #[serde(default)]
    pub dynamic_eq: bool,
    #[serde(default)]
    pub hide_search: bool,
    #[serde(default)]
    pub pro_mic: bool,
    #[serde(default)]
    pub group: bool,
    #[serde(default)]
    pub dongle: bool,
    #[serde(default)]
    pub mic: bool,
    #[serde(default)]
    pub fit_test: bool,
    #[serde(default)]
    pub head_control: bool,
    /// Unlisted model: show a feature once the device has reported it.
    #[serde(default)]
    pub generic: bool,
}

impl Model {
    /// Name for lists, with the model code when several variants share a name.
    pub fn title(&self) -> String {
        let shared = models().iter().filter(|m| m.name == self.name).count() > 1;
        if self.generic {
            "Other ROSE device".into()
        } else if self.id == "RS_COMMON" {
            "Other ROSE device (older)".into()
        } else if shared {
            let suffix = self.id.rsplit('_').next().unwrap_or("");
            if suffix.len() >= 4 && suffix.chars().any(|c| c.is_ascii_digit()) {
                format!("{} ({suffix})", self.name)
            } else {
                self.name.clone()
            }
        } else {
            self.name.clone()
        }
    }

    pub fn supported(&self) -> bool {
        self.proto != Proto::None
    }
}

pub fn models() -> &'static [Model] {
    static MODELS: OnceLock<Vec<Model>> = OnceLock::new();
    MODELS.get_or_init(|| {
        serde_json::from_str(include_str!("../data/models.json")).expect("embedded model catalogue")
    })
}

pub fn by_id(id: &str) -> Option<&'static Model> {
    models().iter().find(|m| m.id == id)
}

/// What a Bluetooth LE advertisement says about a device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Advert {
    pub model: &'static str,
    /// Classic Bluetooth address, when the advertisement carries one.
    pub bt_mac: Option<u64>,
}

fn mac_at(data: &[u8], at: usize) -> Option<u64> {
    let b = data.get(at..at + 6)?;
    let v = b.iter().fold(0u64, |a, &x| (a << 8) | x as u64);
    (v != 0 && v != 0xFFFF_FFFF_FFFF).then_some(v)
}

/// Matches manufacturer data (company id bytes followed by the payload) to a model.
pub fn match_advert(data: &[u8]) -> Option<Advert> {
    let hex: String = data.iter().take(6).map(|b| format!("{b:02x}")).collect();
    let find = |len: usize| {
        let key = hex.get(..len * 2)?;
        models().iter().find(|m| m.id != "AURAMIC" && m.ids.iter().any(|i| i == key))
    };
    let mut model = [6, 4, 3].into_iter().find_map(find)?;
    // The wireless microphone shares its prefix with the generic profile.
    if model.generic && data.get(6) == Some(&4) {
        model = by_id("AURAMIC")?;
    }
    let bt_mac = match model.proto {
        Proto::F8 | Proto::Explorer => mac_at(data, 5),
        _ if model.id == "BUDSFREE" => mac_at(data, 8),
        _ => mac_at(data, 11),
    };
    Some(Advert { model: &model.id, bt_mac })
}

/// Best guess of the model from a paired device's Bluetooth name.
pub fn match_name(name: &str) -> Option<&'static Model> {
    let norm = |s: &str| -> String {
        s.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_lowercase()
    };
    let n = norm(name);
    if n.is_empty() {
        return None;
    }
    let brand = ["roseselsa", "rosetechnics", "rose"];
    let bare = brand.iter().find_map(|b| n.strip_prefix(b)).unwrap_or(&n);
    models()
        .iter()
        .filter(|m| m.supported() && !m.generic && m.id != "RS_COMMON")
        .filter(|m| {
            let k = norm(&m.name);
            let k = brand.iter().find_map(|b| k.strip_prefix(b)).unwrap_or(&k).to_string();
            k.len() >= 3 && (bare == k || bare.starts_with(&k))
        })
        .max_by_key(|m| (norm(&m.name).len(), std::cmp::Reverse(m.id.len())))
}

/// True for names that look like one of the brand's products.
pub fn looks_like_rose(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.contains("rose") || match_name(name).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogue_is_complete() {
        assert_eq!(models().len(), 58);
        let mk2 = by_id("CERAMICS_MK2").unwrap();
        assert_eq!(mk2.proto, Proto::V2);
        assert!(mk2.spp && mk2.game && mk2.dual && mk2.find);
        assert_eq!(mk2.codecs, [Codec::AacSbc, Codec::Ldac]);
        assert_eq!(mk2.eq.as_ref().unwrap().since, 154);
        for m in models() {
            if m.supported() && !m.mic {
                assert!(!m.battery.is_empty(), "{} has no battery slots", m.id);
                assert!(!m.ids.is_empty(), "{} has no advertisement id", m.id);
            }
        }
    }

    #[test]
    fn titles_are_unique() {
        let mut t: Vec<String> =
            models().iter().filter(|m| m.supported()).map(|m| m.title()).collect();
        t.sort();
        let n = t.len();
        t.dedup();
        assert_eq!(t.len(), n, "{t:?}");
    }

    #[test]
    fn adverts() {
        let mut d = vec![0x0b, 0x0e, 0x0a, 0x0c, 0, 0, 1, 1, 0, 0, 0];
        d.extend([1, 2, 3, 4, 5, 6]);
        let a = match_advert(&d).unwrap();
        assert_eq!(a.model, "CERAMICS_MK2");
        assert_eq!(a.bt_mac, Some(0x0102_0304_0506));
        let mut m = vec![0x0a, 0x0b, 0x0a, 0x0c, 0, 0, 4];
        assert_eq!(match_advert(&m).unwrap().model, "AURAMIC");
        m[6] = 1;
        assert_eq!(match_advert(&m).unwrap().model, "RS_COMMON_V2");
        assert_eq!(match_advert(&[0xf1, 2, 3, 9, 9]).unwrap().model, "EARFREE_I3");
        assert!(match_advert(&[1, 9, 3, 4, 5]).is_none());
    }

    #[test]
    fn names() {
        assert_eq!(match_name("ROSE CERAMICS-MK2").unwrap().id, "CERAMICS_MK2");
        assert_eq!(match_name("CERAMICS").unwrap().id, "CERAMICS");
        assert_eq!(match_name("ROSESELSA EarFeel i7s").unwrap().id, "EARFEEL_I7S");
        assert!(match_name("Galaxy Buds").is_none());
    }
}
