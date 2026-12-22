#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]

mod app;
mod config;
mod diag;
mod link;
mod model;
mod pages;
mod proto;
mod state;
mod system;
mod ui;

use eframe::egui;

/// 128 × 128 RGBA, made by tools/make_icon.py.
pub const ICON: &[u8] = include_bytes!("../assets/icon128.rgba");

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |name: &str| {
        args.iter().position(|a| a == name).map(|i| args.get(i + 1).map(String::as_str))
    };
    if let Some(v) = value("--diagnose") {
        diag::run(v.and_then(|s| s.parse().ok()).unwrap_or(12));
        return Ok(());
    }
    let Some(_instance) = system::single_instance() else { return Ok(()) };

    let mut config = config::Config::load();
    // Development helpers: `--preview MODEL_ID`, `--page sound`, `--theme light`.
    let preview = value("--preview").flatten().and_then(model::by_id);
    match value("--theme").flatten() {
        Some("light") => config.theme_mode = config::ThemeMode::Light,
        Some("dark") => config.theme_mode = config::ThemeMode::Dark,
        _ => {}
    }
    let page = match value("--page").flatten() {
        Some("sound") => app::Page::Sound,
        Some("controls") => app::Page::Controls,
        Some("settings") => app::Page::Settings,
        _ => app::Page::Device,
    };
    let height = value("--height").flatten().and_then(|h| h.parse().ok()).unwrap_or(680.0);

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(system::TITLE)
            .with_inner_size([900.0, height])
            .with_min_inner_size([760.0, 560.0])
            .with_icon(egui::IconData { rgba: ICON.to_vec(), width: 128, height: 128 }),
        centered: true,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        system::TITLE,
        options,
        Box::new(move |cc| {
            let mut app = app::RoseApp::new(cc, config, preview);
            app.show_page(page);
            Ok(Box::new(app))
        }),
    )
}
