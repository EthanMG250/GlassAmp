//! Embeds the app icon and version info into glassamp.exe (Windows only).
//! If the Windows resource compiler isn't available this only prints a warning; the build still succeeds.
fn main() {
    println!("cargo:rerun-if-changed=assets/glassamp.ico");
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(windows)]
    {
        if std::env::var("CARGO_CFG_TARGET_OS").map_or(false, |t| t == "windows") {
            let mut res = winresource::WindowsResource::new();
            res.set_icon("assets/glassamp.ico");
            res.set("ProductName", "GlassAmp");
            res.set("FileDescription", "GlassAmp / Amp music player");
            res.set("LegalCopyright", "MIT License");
            if let Err(e) = res.compile() {
                println!("cargo:warning=could not embed the exe icon: {e}");
            }
        }
    }
}
