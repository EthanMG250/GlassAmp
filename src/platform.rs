//! Everything that differs between Windows/desktop and Android.
use std::{
    path::PathBuf,
    sync::OnceLock,
};

/// Run code that calls into a third-party codec/tag library; a panic becomes `None`
/// instead of crashing the app.
pub fn guard<T>(f: impl FnOnce() -> T) -> Option<T> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).ok()
}

/// Writes panics to `crash.log` in the data folder (and keeps the default hook).
pub fn install_panic_log() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = std::fs::create_dir_all(data_dir());
        let line = format!("{info}\n{}\n---\n", std::backtrace::Backtrace::force_capture());
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(data_dir().join("crash.log")) {
            let _ = f.write_all(line.as_bytes());
        }
        default(info);
    }));
}

pub const ANDROID: bool = cfg!(target_os = "android");
static DATA: OnceLock<PathBuf> = OnceLock::new();

/// Android passes its private files dir here from `android_main`.
pub fn set_data_dir(p: PathBuf) {
    let _ = DATA.set(p);
}
pub fn data_dir() -> PathBuf {
    DATA.get()
        .cloned()
        .unwrap_or_else(|| dirs::config_dir().unwrap_or_default().join("GlassAmp"))
}
pub fn music_dir() -> Option<PathBuf> {
    if ANDROID {
        Some(PathBuf::from("/storage/emulated/0/Music"))
    } else {
        dirs::audio_dir()
    }
}

#[cfg(not(target_os = "android"))]
mod imp {
    use std::path::PathBuf;
    pub fn pick_files(name: &str, exts: &[&str]) -> Vec<PathBuf> {
        rfd::FileDialog::new().add_filter(name, exts).pick_files().unwrap_or_default()
    }
    pub fn pick_file(name: &str, exts: &[&str]) -> Option<PathBuf> {
        rfd::FileDialog::new().add_filter(name, exts).pick_file()
    }
    pub fn pick_folder() -> Option<PathBuf> {
        rfd::FileDialog::new().pick_folder()
    }
    pub fn save_file(file: &str, name: &str, exts: &[&str]) -> Option<PathBuf> {
        rfd::FileDialog::new().set_file_name(file).add_filter(name, exts).save_file()
    }
    pub fn open_url(u: &str) {
        let _ = open::that(u);
    }
}
#[cfg(target_os = "android")]
mod imp {
    use std::path::PathBuf;
    pub fn pick_files(_: &str, _: &[&str]) -> Vec<PathBuf> {
        vec![]
    }
    pub fn pick_file(_: &str, _: &[&str]) -> Option<PathBuf> {
        None
    }
    /// No folder picker on Android yet: "Add folder" scans the shared Music folder.
    pub fn pick_folder() -> Option<PathBuf> {
        super::music_dir()
    }
    pub fn save_file(_: &str, _: &str, _: &[&str]) -> Option<PathBuf> {
        None
    }
    pub fn open_url(_: &str) {}
}
pub use imp::*;
