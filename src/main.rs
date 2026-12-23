#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]

mod app;
mod config;
mod diag;
mod link;
mod model;
mod pages;
mod pictures;
mod popup;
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
    match (value("--popup").flatten(), value("--card").flatten()) {
        (Some(address), _) => return popup::run(address),
        (_, Some(card)) => return popup::run_card(card),
        _ => {}
    }
    if value("--watch").is_some() {
        popup::watch();
        return Ok(());
    }
    let Some(_instance) = system::single_instance() else { return Ok(()) };

    #[cfg_attr(not(debug_assertions), allow(unused_mut))]
    let mut config = config::Config::load();
    #[cfg(not(debug_assertions))]
    system::watch_connections(config.watches());
    let mut size = config.window.unwrap_or([900.0, 700.0]);
    // Development builds can open a pretend device: `--sample MODEL_ID --page sound --theme light`.
    #[cfg(debug_assertions)]
    let (sample, page) = {
        match value("--theme").flatten() {
            Some("light") => config.theme_mode = config::ThemeMode::Light,
            Some("dark") => config.theme_mode = config::ThemeMode::Dark,
            _ => {}
        }
        if let Some(h) = value("--height").flatten().and_then(|h| h.parse().ok()) {
            size = [value("--width").flatten().and_then(|w| w.parse().ok()).unwrap_or(900.0), h];
        }
        let page = match value("--page").flatten() {
            Some("sound") => app::Page::Sound,
            Some("controls") => app::Page::Controls,
            Some("settings") => app::Page::Settings,
            _ => app::Page::Device,
        };
        (value("--sample").flatten().and_then(model::by_id), page)
    };
    size = [size[0].clamp(760.0, 2600.0), size[1].clamp(560.0, 2000.0)];

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(system::TITLE)
            .with_inner_size(size)
            .with_clamp_size_to_monitor_size(true)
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
            #[cfg_attr(not(debug_assertions), allow(unused_mut))]
            let mut app = app::RoseApp::new(cc, config);
            #[cfg(debug_assertions)]
            {
                if let Some(m) = sample {
                    app.open_sample(m);
                }
                app.show_page(page);
            }
            Ok(Box::new(app))
        }),
    )
}
