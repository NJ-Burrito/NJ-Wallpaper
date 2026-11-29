#![windows_subsystem = "windows"]
mod config;
mod desktop;
mod monitors;

fn main() {
    let settings = std::env::args().any(|a| a == "--settings");
    let _ = settings;
}
