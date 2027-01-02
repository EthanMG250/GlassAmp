#[cfg(not(target_os = "android"))]
mod ancle;
#[cfg(not(target_os = "android"))]
mod anle;
#[cfg(not(target_os = "android"))]
mod avtags;
mod app;
mod cider;
mod discord;
mod engine;
mod eq;
mod icons;
mod meta;
mod midi;
mod model;
#[cfg(target_os = "linux")]
mod mpris;
mod platform;
mod playlist_io;
mod skin;
mod spotify;
mod theme;
mod ui_eq;
mod ui_extra;
mod ui_main;
mod ui_mini;
mod ui_theme;
mod ui_viz;
mod viz;
mod widgets;

/// Shown in Settings and Credits.
pub const VERSION_LABEL: &str = "v1.1 release";

pub const LOGO_PNG: &[u8] = include_bytes!("../assets/logo.png");
pub const ETHAN_PNG: &[u8] = include_bytes!("../assets/ethanmg250.png");
pub const RAYLA_PNG: &[u8] = include_bytes!("../assets/rayla.png");

#[cfg(not(target_os = "android"))]
pub fn desktop_main() -> eframe::Result {
    use eframe::egui;
    platform::install_panic_log();
    let icon = image::load_from_memory(LOGO_PNG).ok().map(|i| {
        let i = i.to_rgba8();
        egui::IconData { width: i.width(), height: i.height(), rgba: i.into_raw() }
    });
    let mut vp = egui::ViewportBuilder::default()
        .with_title("GlassAmp")
        .with_app_id("glassamp")
        .with_inner_size([1240.0, 800.0])
        .with_min_inner_size([900.0, 600.0])
        .with_decorations(false)
        .with_drag_and_drop(true);
    if let Some(i) = icon {
        vp = vp.with_icon(i);
    }
    let options = eframe::NativeOptions { viewport: vp, renderer: eframe::Renderer::Wgpu, ..Default::default() };
    eframe::run_native("GlassAmp", options, Box::new(|cc| Ok(Box::new(app::App::new(cc)))))
}

#[cfg(target_os = "android")]
pub fn desktop_main() -> Result<(), String> {
    Ok(())
}

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: winit::platform::android::activity::AndroidApp) {
    android_logger::init_once(android_logger::Config::default().with_max_level(log::LevelFilter::Info));
    platform::install_panic_log();
    if let Some(p) = app.internal_data_path() {
        platform::set_data_dir(p);
    }
    let options = eframe::NativeOptions { android_app: Some(app), renderer: eframe::Renderer::Wgpu, ..Default::default() };
    let _ = eframe::run_native("GlassAmp", options, Box::new(|cc| Ok(Box::new(app::App::new(cc)))));
}
