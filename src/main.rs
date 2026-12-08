#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod app;
mod audio;
mod design;
mod devices;
#[cfg(windows)]
mod global_hotkeys;
mod storage;
mod window;
#[cfg(windows)]
mod windows_input;
fn main() -> eframe::Result<()> {
    #[cfg(windows)]
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--check-vb-cable")) {
        std::process::exit(if devices::vb_cable_available() { 0 } else { 1 });
    }

    eframe::run_native(
        "Make Audio Shine",
        eframe::NativeOptions {
            viewport: eframe::egui::ViewportBuilder::default()
                .with_inner_size([1050.0, 690.0])
                .with_min_inner_size([660.0, 450.0])
                .with_decorations(false)
                .with_icon(design::window_icon()),
            renderer: eframe::Renderer::Glow,
            ..Default::default()
        },
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}
