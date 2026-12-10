#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(windows)]
#[allow(dead_code)]
mod design;
#[cfg(windows)]
mod setup_windows;
#[cfg(windows)]
#[allow(dead_code)]
mod storage;
#[cfg(windows)]
mod windows_graphics;

#[cfg(windows)]
fn main() {
    if let Err(message) = setup_windows::run() {
        windows_graphics::show_error("Make Audio Shine Setup", &message);
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Make Audio Shine Setup is available on Windows.");
}
