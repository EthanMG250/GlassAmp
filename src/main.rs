#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if let Err(e) = glassamp::desktop_main() {
        eprintln!("GlassAmp failed to start: {e}");
    }
}
