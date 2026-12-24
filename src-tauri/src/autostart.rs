//! Starts Breaksmith at login. It takes over the entry that the Electron version made.

#[cfg(windows)]
mod system {
    use std::ptr::null_mut;
    use windows_sys::core::PCWSTR;
    use windows_sys::w;
    use windows_sys::Win32::System::Registry::{
        RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ,
    };

    const KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    /// Task Manager keeps here what the user turned off.
    const APPROVED: PCWSTR =
        w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run");
    const NAME: PCWSTR = w!("io.github.ysntrkc.breaksmith");

    fn command() -> String {
        format!("\"{}\"", std::env::current_exe().unwrap_or_default().display())
    }

    fn current() -> Option<String> {
        let mut text = [0u16; 1024];
        let mut size = size_of_val(&text) as u32;
        // SAFETY: the size is the one of the buffer, and only text is accepted.
        let status = unsafe {
            RegGetValueW(HKEY_CURRENT_USER, KEY, NAME, RRF_RT_REG_SZ, null_mut(), text.as_mut_ptr().cast(), &mut size)
        };
        let length = text.iter().position(|unit| *unit == 0)?;
        (status == 0).then(|| String::from_utf16_lossy(&text[..length]))
    }

    pub fn exists() -> bool {
        current().is_some()
    }

    pub fn is_enabled() -> bool {
        current().is_some_and(|current| current.eq_ignore_ascii_case(&command()))
    }

    pub fn set(on: bool) -> Result<(), String> {
        // SAFETY: the text ends with a zero and its size is given in bytes.
        let status = unsafe {
            if on {
                RegDeleteKeyValueW(HKEY_CURRENT_USER, APPROVED, NAME);
                let text: Vec<u16> = command().encode_utf16().chain([0]).collect();
                RegSetKeyValueW(HKEY_CURRENT_USER, KEY, NAME, REG_SZ, text.as_ptr().cast(), text.len() as u32 * 2)
            } else if exists() {
                RegDeleteKeyValueW(HKEY_CURRENT_USER, KEY, NAME)
            } else {
                0
            }
        };
        if status == 0 { Ok(()) } else { Err(std::io::Error::from_raw_os_error(status as i32).to_string()) }
    }
}

#[cfg(target_os = "macos")]
mod system {
    use objc2_service_management::{SMAppService, SMAppServiceStatus};

    pub fn exists() -> bool {
        is_enabled()
    }

    pub fn is_enabled() -> bool {
        // SAFETY: a query about this app itself.
        unsafe { SMAppService::mainAppService().status() == SMAppServiceStatus::Enabled }
    }

    pub fn set(on: bool) -> Result<(), String> {
        // SAFETY: both only change the login item of this app.
        let result = unsafe {
            let service = SMAppService::mainAppService();
            if on { service.registerAndReturnError() } else { service.unregisterAndReturnError() }
        };
        result.map_err(|error| error.localizedDescription().to_string())
    }
}

#[cfg(target_os = "linux")]
mod system {
    use std::path::PathBuf;

    fn file() -> PathBuf {
        crate::paths::app_data().join("autostart/breaksmith.desktop")
    }

    /// The desktop passes over the entry once the app is uninstalled.
    fn entry() -> String {
        let exe = std::env::current_exe().unwrap_or_default().display().to_string();
        // This is how Linux marks an app that was updated while it runs.
        let exe = exe.trim_end_matches(" (deleted)");
        format!("[Desktop Entry]\nType=Application\nVersion=1.0\nName=Breaksmith\nIcon=breaksmith\nExec=\"{exe}\"\nTryExec={exe}\nTerminal=false\n")
    }

    pub fn exists() -> bool {
        file().exists()
    }

    pub fn is_enabled() -> bool {
        std::fs::read_to_string(file()).is_ok_and(|text| text == entry())
    }

    pub fn set(on: bool) -> Result<(), String> {
        let result = if on {
            crate::settings::write_atomically(&file(), entry().as_bytes())
        } else if exists() {
            std::fs::remove_file(file())
        } else {
            Ok(())
        };
        result.map_err(|error| error.to_string())
    }
}

pub use system::exists;

pub fn set(on: bool) {
    if on == system::is_enabled() && on == exists() {
        return;
    }
    crate::info!("setting autostart to {on}");
    if let Err(error) = system::set(on) {
        crate::warning!("could not set autostart to {on}: {error}");
    }
}
