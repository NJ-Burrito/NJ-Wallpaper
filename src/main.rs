#![windows_subsystem = "windows"]
mod config;
mod desktop;
mod monitors;
mod gfx;
mod surface;
mod media;

fn main() {
    let settings = std::env::args().any(|a| a == "--settings");
    let _ = settings;
}
