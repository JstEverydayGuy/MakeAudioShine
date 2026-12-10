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
mod windows_graphics;
#[cfg(windows)]
mod windows_input;
fn main() -> eframe::Result<()> {
    #[cfg(windows)]
    match std::env::args_os().nth(1).as_deref() {
        Some(arg) if arg == "--check-vb-cable" => {
            std::process::exit(if devices::vb_cable_available() { 0 } else { 1 });
        }
        Some(arg) if arg == "--remove-installed-data" => {
            std::process::exit(if storage::remove_installed_data().is_ok() {
                0
            } else {
                1
            });
        }
        _ => {}
    }

    let viewport = eframe::egui::ViewportBuilder::default()
        .with_inner_size([1050.0, 690.0])
        .with_min_inner_size([660.0, 450.0])
        .with_decorations(false)
        .with_icon(design::window_icon());
    #[cfg(windows)]
    let options = if std::env::args_os().any(|arg| arg == "--opengl") {
        eframe::NativeOptions {
            viewport,
            renderer: eframe::Renderer::Glow,
            dithering: false,
            ..Default::default()
        }
    } else {
        windows_graphics::options(viewport, std::env::args_os().any(|arg| arg == "--software"))
    };
    #[cfg(not(windows))]
    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };

    let result = eframe::run_native(
        "Make Audio Shine",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    );
    #[cfg(windows)]
    if let Err(error) = &result {
        windows_graphics::show_error("Make Audio Shine", &format!(
            "The application could not open its window.\n\n{error}\n\nTry starting with --software, or use --opengl if DirectX 12 is unavailable."
        ));
    }
    result
}
