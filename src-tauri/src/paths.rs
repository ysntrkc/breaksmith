//! Where Breaksmith keeps its files: the same folders as the Electron version.

use std::path::PathBuf;
use std::sync::OnceLock;

fn home() -> PathBuf {
    let variable = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(variable).map(PathBuf::from).unwrap_or_default()
}

/// The folder that holds the settings folders of all apps.
pub fn app_data() -> PathBuf {
    if cfg!(windows) {
        std::env::var_os("APPDATA").map_or_else(|| home().join("AppData/Roaming"), PathBuf::from)
    } else if cfg!(target_os = "macos") {
        home().join("Library/Application Support")
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .unwrap_or_else(|| home().join(".config"))
    }
}

/// The portable version is the app itself in a file whose name says so. It keeps its data next to it.
fn portable_data() -> Option<PathBuf> {
    static DATA: OnceLock<Option<PathBuf>> = OnceLock::new();
    DATA.get_or_init(|| {
        let exe = std::env::current_exe().ok()?;
        let is_portable = cfg!(windows) && exe.file_name()?.to_string_lossy().contains("Portable");
        is_portable.then(|| exe.with_file_name("Data"))
    })
    .clone()
}

pub fn is_portable() -> bool {
    portable_data().is_some()
}

pub fn user_data() -> PathBuf {
    portable_data().unwrap_or_else(|| app_data().join("Breaksmith"))
}

/// Where Windows and Linux keep the cache of the web view.
pub fn web_view_data() -> PathBuf {
    if let Some(data) = portable_data() {
        return data.join("WebView");
    }
    let local = if cfg!(windows) { std::env::var_os("LOCALAPPDATA").map(PathBuf::from) } else { None };
    local.map_or_else(|| user_data().join("WebView"), |local| local.join("Breaksmith WebView"))
}

pub fn log_file() -> PathBuf {
    if cfg!(target_os = "macos") {
        home().join("Library/Logs/Breaksmith/main.log")
    } else {
        user_data().join("logs").join("main.log")
    }
}
