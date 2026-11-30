// Embeds the NJ-Wallpaper icon, version info and the app manifest into NJ-Wallpaper.exe.
fn main() {
    println!("cargo:rerun-if-changed=assets/app.ico");
    println!("cargo:rerun-if-changed=assets/app.manifest");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("assets/app.ico")
            .set_manifest_file("assets/app.manifest")
            .set("ProductName", "NJ-Wallpaper")
            .set("FileDescription", "NJ-Wallpaper: light live wallpaper for Windows")
            .set("CompanyName", "Nader Alzghoul (NJ-Burrito)")
            .set("LegalCopyright", "© 2026 Nader Alzghoul")
            .set("OriginalFilename", "NJ-Wallpaper.exe");
        r.compile().expect("embed resources");
    }
}
