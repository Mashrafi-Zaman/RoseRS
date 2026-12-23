//! Product pictures. They belong to ROSE and are not part of RoseRS: they come from the
//! copies the ROSELINK app keeps on this PC. Without them the app draws the device itself.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use eframe::egui::{
    pos2, ColorImage, Context, Painter, Rect, TextureHandle, TextureOptions, Vec2,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::model::Model;

/// The pictures of a device in one colour, by the number ROSELINK files them under.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Set {
    /// The whole product, for earphones in their open case.
    pub main: String,
    #[serde(default)]
    pub left: String,
    #[serde(default)]
    pub right: String,
    /// ROSELINK's number of the colour.
    #[serde(default)]
    pub color: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum View {
    /// The whole product.
    Whole,
    /// Left and right earphone side by side.
    Pair,
}

/// Where the numbers can't be read any more, as after ROSELINK was reinstalled.
const CERAMICS_MK2: [[&str; 3]; 3] = [
    ["2058125152408371201", "2058734331657519105", "2058734365058838530"],
    ["2058124953657081858", "2058794203860217858", "2058794252551892993"],
    ["2058125237689036801", "2058794309676236802", "2058794336125517826"],
];

#[derive(Default)]
struct Store {
    /// Picture sets per model id.
    sets: BTreeMap<String, Vec<Set>>,
    /// `main` number of the colour chosen for a device address.
    chosen: BTreeMap<String, String>,
    textures: BTreeMap<String, Option<TextureHandle>>,
}

fn store() -> &'static Mutex<Store> {
    static S: OnceLock<Mutex<Store>> = OnceLock::new();
    S.get_or_init(Mutex::default)
}

/// The colours chosen by the user, per Bluetooth address.
pub fn set_chosen(colors: &BTreeMap<String, String>) {
    if let Ok(mut s) = store().lock() {
        s.chosen = colors.clone();
    }
}

fn own_dir() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("RoseRS").join("pictures"))
}

/// File numbers are digits only, so a listed number can never point outside the folder.
fn valid(id: &str) -> bool {
    (6..=24).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit())
}

fn plain(s: &str) -> String {
    s.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_lowercase()).collect()
}

fn text(v: &Value, key: &str) -> String {
    match v.get(key) {
        Some(Value::String(s)) => s.trim().to_owned(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

fn set_of(v: &Value) -> Option<Set> {
    let id = |k: &str| Some(text(v, k)).filter(|s| valid(s)).unwrap_or_default();
    let main = [id("mainImgFileId"), id("thumbnailImgFileId")].into_iter().find(|s| !s.is_empty())?;
    Some(Set { main, left: id("leftImgFileId"), right: id("rightImgFileId"), color: text(v, "id") })
}

/// Picture sets and the chosen colour of `id` in ROSELINK's settings. Only looks at the
/// picture entries, everything else in that file is ignored.
fn from_settings(all: &serde_json::Map<String, Value>, id: &str) -> (Vec<Set>, Option<String>) {
    const LIST: &str = "flutter.ear:resource:";
    const COLOR: &str = "flutter.ear:resource:selected_color:";
    let id = plain(id);
    let mut sets: Vec<Set> = Vec::new();
    let mut add = |s: Option<Set>| {
        if let Some(s) = s {
            match sets.iter_mut().find(|x| x.main == s.main) {
                // The colour list repeats the standard colour, with its number.
                Some(x) if x.color != s.color && !s.color.is_empty() => *x = s,
                Some(_) => {}
                None => sets.push(s),
            }
        }
    };
    for (k, v) in all {
        let Some(name) = k.strip_prefix(LIST).filter(|_| !k.starts_with(COLOR)) else { continue };
        let name = plain(name);
        let rest = name.strip_prefix(&id);
        // Some models are listed once per colour.
        if !rest.is_some_and(|r| matches!(r, "" | "gray" | "black" | "white" | "green" | "pink")) {
            continue;
        }
        let Some(Ok(v)) = v.as_str().map(serde_json::from_str::<Value>) else { continue };
        add(set_of(&v).map(|s| Set { color: String::new(), ..s }));
        for c in v.get("colorList").and_then(Value::as_array).into_iter().flatten() {
            add(set_of(c));
        }
    }
    let color = all.iter().find_map(|(k, v)| {
        let name = k.strip_prefix(COLOR)?.split(':').next()?;
        (plain(name) == id).then(|| v.as_str().map(str::to_owned)).flatten()
    });
    let main = color.and_then(|c| sets.iter().find(|s| s.color == c)).map(|s| s.main.clone());
    (sets, main)
}

/// Copies a picture into RoseRS's own folder, so it stays when ROSELINK is removed.
fn bring(own: &Path, theirs: &Path, id: &str) -> bool {
    let to = own.join(id);
    if to.exists() {
        return true;
    }
    if !valid(id) {
        return false;
    }
    let found = [String::new(), ".png".into(), ".webp".into(), ".jpg".into()]
        .iter()
        .map(|e| theirs.join(format!("{id}{e}")))
        .find(|p| p.metadata().is_ok_and(|m| m.is_file() && m.len() < 8_000_000));
    found.is_some_and(|p| std::fs::create_dir_all(own).is_ok() && std::fs::copy(p, to).is_ok())
}

/// The picture sets of a model that are really there, the preferred one first.
fn sets(s: &mut Store, model: &Model) -> Vec<Set> {
    if let Some(v) = s.sets.get(&model.id) {
        return v.clone();
    }
    let find = || -> Option<Vec<Set>> {
        let own = own_dir()?;
        let theirs = dirs::document_dir().unwrap_or_default().join("cache");
        let settings = dirs::config_dir()?
            .join("cn.ikaile.ruoshui.client")
            .join("RoseLink")
            .join("shared_preferences.json");
        let index = own.join(format!("{}.json", plain(&model.id)));
        let all: Option<serde_json::Map<String, Value>> =
            std::fs::read(settings).ok().and_then(|b| serde_json::from_slice(&b).ok());
        let (mut list, first) = all.map(|a| from_settings(&a, &model.id)).unwrap_or_default();
        if list.is_empty() {
            list = std::fs::read(&index).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        }
        if list.is_empty() && model.id.starts_with("CERAMICS_MK2") {
            list = CERAMICS_MK2
                .iter()
                .map(|[m, l, r]| Set { main: (*m).into(), left: (*l).into(), right: (*r).into(), ..Set::default() })
                .collect();
        }
        list.retain_mut(|x| {
            for side in [&mut x.left, &mut x.right] {
                if !bring(&own, &theirs, side) {
                    side.clear();
                }
            }
            bring(&own, &theirs, &x.main)
        });
        if let Some(i) = first.and_then(|m| list.iter().position(|x| x.main == m)) {
            let x = list.remove(i);
            list.insert(0, x);
        }
        if let (false, Ok(json)) = (list.is_empty(), serde_json::to_vec(&list)) {
            let _ = std::fs::write(index, json);
        }
        Some(list)
    };
    let list = find().unwrap_or_default();
    s.sets.insert(model.id.clone(), list.clone());
    list
}

/// Looks for the pictures again, for a device that was connected in ROSELINK meanwhile.
pub fn refresh() {
    if let Ok(mut s) = store().lock() {
        s.sets.clear();
        s.textures.retain(|_, t| t.is_some());
    }
}

/// Every colour there are pictures of, by the number of its main picture.
pub fn colors(model: &Model) -> Vec<String> {
    let Ok(mut s) = store().lock() else { return Vec::new() };
    sets(&mut s, model).into_iter().map(|x| x.main).collect()
}

/// The colour shown for a device.
pub fn color_of(model: &Model, key: &str) -> Option<String> {
    let Ok(mut s) = store().lock() else { return None };
    pick(&mut s, model, key).map(|x| x.main)
}

fn pick(s: &mut Store, model: &Model, key: &str) -> Option<Set> {
    let list = sets(s, model);
    let want = s.chosen.get(key);
    list.iter().find(|x| Some(&x.main) == want).or(list.first()).cloned()
}

fn decode(bytes: &[u8]) -> Option<ColorImage> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?;
    let mut limits = image::Limits::default();
    (limits.max_image_width, limits.max_image_height) = (Some(4096), Some(4096));
    reader.limits(limits);
    let img = reader.decode().ok()?.into_rgba8();
    // The files have empty borders of different sizes.
    let (mut x0, mut y0, mut x1, mut y1) = (img.width(), img.height(), 0, 0);
    for (x, y, p) in img.enumerate_pixels() {
        if p[3] > 8 {
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
        }
    }
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let part = image::imageops::crop_imm(&img, x0, y0, x1 - x0, y1 - y0).to_image();
    let scale = 640.0 / part.width().max(part.height()) as f32;
    let part = if scale < 1.0 {
        let size = |v: u32| ((v as f32 * scale).round() as u32).max(1);
        image::imageops::thumbnail(&part, size(part.width()), size(part.height()))
    } else {
        part
    };
    Some(ColorImage::from_rgba_unmultiplied([part.width() as usize, part.height() as usize], &part))
}

fn texture(s: &mut Store, ctx: &Context, id: &str) -> Option<TextureHandle> {
    if id.is_empty() {
        return None;
    }
    if !s.textures.contains_key(id) {
        let img = own_dir().and_then(|d| std::fs::read(d.join(id)).ok()).and_then(|b| decode(&b));
        let options = TextureOptions {
            mipmap_mode: Some(eframe::egui::TextureFilter::Linear),
            ..TextureOptions::LINEAR
        };
        let t = img.map(|i| ctx.load_texture(format!("picture {id}"), i, options));
        s.textures.insert(id.to_owned(), t);
    }
    s.textures[id].clone()
}

fn fit(size: Vec2, r: Rect) -> Rect {
    let k = (r.width() / size.x).min(r.height() / size.y);
    Rect::from_center_size(r.center(), size * k)
}

fn put(p: &Painter, t: &TextureHandle, r: Rect) {
    let white = eframe::egui::Color32::WHITE;
    p.image(t.id(), fit(t.size_vec2(), r), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), white);
}

/// Draws the picture of a device in `r`. False when there is none.
pub fn draw(p: &Painter, model: &Model, key: &str, view: View, r: Rect) -> bool {
    let Ok(mut s) = store().lock() else { return false };
    let Some(set) = pick(&mut s, model, key) else { return false };
    if view == View::Pair {
        let both = (texture(&mut s, p.ctx(), &set.left), texture(&mut s, p.ctx(), &set.right));
        if let (Some(a), Some(b)) = both {
            let gap = r.width() * 0.05;
            put(p, &a, Rect::from_min_max(r.min, pos2(r.center().x - gap / 2.0, r.bottom())));
            put(p, &b, Rect::from_min_max(pos2(r.center().x + gap / 2.0, r.top()), r.max));
            return true;
        }
    }
    let Some(t) = texture(&mut s, p.ctx(), &set.main) else { return false };
    put(p, &t, r);
    true
}

/// Draws one colour, for choosing between them.
pub fn draw_color(p: &Painter, main: &str, r: Rect) {
    if let Some(t) = store().lock().ok().and_then(|mut s| texture(&mut s, p.ctx(), main)) {
        put(p, &t, r);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_only_picture_entries() {
        let list = r#"{"mainImgFileId":"100000001","leftImgFileId":"100000002","rightImgFileId":"-1",
            "colorList":[{"id":7,"mainImgFileId":"100000001","leftImgFileId":"100000002"},
                         {"id":"8","mainImgFileId":"100000005"},{"id":"9","mainImgFileId":"../secret"}]}"#;
        let all = serde_json::json!({
            "flutter.token": "x",
            "flutter.ear:resource:agatex": list,
            "flutter.ear:resource:agate": "not json",
            "flutter.ear:resource:selected_color:agatex:41-42": "8",
        });
        let (sets, first) = from_settings(all.as_object().unwrap(), "AGATE_X");
        assert_eq!(sets.len(), 2);
        assert_eq!((sets[0].left.as_str(), sets[0].right.as_str(), sets[0].color.as_str()), ("100000002", "", "7"));
        assert_eq!(first.as_deref(), Some("100000005"));
        assert!(from_settings(all.as_object().unwrap(), "AGATE").0.is_empty());
    }

    #[test]
    fn numbers_cannot_be_paths() {
        assert!(valid("2058125152408371201"));
        assert!(!valid("..") && !valid("../../x") && !valid("") && !valid("C:\\a1234567"));
    }

    #[test]
    fn empty_borders_are_cut() {
        let mut i = image::RgbaImage::new(100, 60);
        for x in 40..60 {
            for y in 20..30 {
                i.put_pixel(x, y, image::Rgba([10, 20, 30, 255]));
            }
        }
        let mut b = std::io::Cursor::new(Vec::new());
        i.write_to(&mut b, image::ImageFormat::Png).unwrap();
        assert_eq!(decode(b.get_ref()).unwrap().size, [20, 10]);
        assert!(decode(b"junk").is_none());
    }
}
