#![windows_subsystem = "windows"]
mod config;

fn main() {
    let settings = std::env::args().any(|a| a == "--settings");
    let _ = settings;
}
