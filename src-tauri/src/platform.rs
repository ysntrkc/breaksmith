//! The few things about windows that only one system has.

use tauri::{AppHandle, WebviewWindow};

/// The names the pages know the systems by.
pub const NAME: &str = if cfg!(windows) {
    "win32"
} else if cfg!(target_os = "macos") {
    "darwin"
} else {
    "linux"
};

/// Gives the title bar the color of the page below it. Windows 10 keeps its own color.
#[cfg(windows)]
pub fn color_caption(window: &WebviewWindow, is_dark: bool) {
    use windows_sys::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE,
    };
    let Ok(handle) = window.hwnd() else { return };
    let color: u32 = if is_dark { 0x001a1713 } else { 0x00ebe8e4 };
    for (attribute, value) in [(DWMWA_USE_IMMERSIVE_DARK_MODE, is_dark as u32), (DWMWA_CAPTION_COLOR, color)] {
        // SAFETY: both attributes take four bytes.
        unsafe { DwmSetWindowAttribute(handle.0 as _, attribute as u32, (&raw const value).cast(), 4) };
    }
}

#[cfg(not(windows))]
pub fn color_caption(_window: &WebviewWindow, _is_dark: bool) {}

/// Shows a window without taking the focus from the app in use.
#[cfg(not(target_os = "macos"))]
pub fn show_on_top(window: &WebviewWindow) {
    let _ = window.show();
}

/// The Mac also has a menu bar, a Dock and full screen apps to get above.
#[cfg(target_os = "macos")]
pub fn show_on_top(window: &WebviewWindow) {
    use objc2_app_kit::{NSPopUpMenuWindowLevel, NSWindow, NSWindowCollectionBehavior};
    let on_main = window.clone();
    let _ = window.run_on_main_thread(move || {
        let Ok(handle) = on_main.ns_window() else { return };
        // SAFETY: the window lives as long as its handle, and this is the main thread.
        let window = unsafe { &*handle.cast::<NSWindow>() };
        window.setLevel(NSPopUpMenuWindowLevel);
        window.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::IgnoresCycle,
        );
        window.orderFrontRegardless();
    });
}

/// Keeps people from switching apps during a full screen break on the Mac.
#[cfg(target_os = "macos")]
pub fn use_kiosk(app: &AppHandle, on: bool) {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSApplicationPresentationOptions as Options};
    let _ = app.run_on_main_thread(move || {
        let Some(marker) = MainThreadMarker::new() else { return };
        let app = NSApplication::sharedApplication(marker);
        if on {
            #[allow(deprecated)]
            app.activateIgnoringOtherApps(true);
            app.setPresentationOptions(
                Options::HideDock
                    | Options::HideMenuBar
                    | Options::DisableProcessSwitching
                    | Options::DisableForceQuit
                    | Options::DisableHideApplication,
            );
        } else {
            app.setPresentationOptions(Options::Default);
        }
    });
}

#[cfg(not(target_os = "macos"))]
pub fn use_kiosk(_app: &AppHandle, _on: bool) {}

/// Only on the Mac a click on a window that takes no focus still makes its app the active one.
#[cfg(target_os = "macos")]
pub fn is_active(app: &AppHandle) -> bool {
    let is_active = crate::monitors::on_main(app, |_| {
        let marker = objc2::MainThreadMarker::new()?;
        Some(objc2_app_kit::NSApplication::sharedApplication(marker).isActive())
    });
    is_active.flatten().unwrap_or(false)
}

#[cfg(not(target_os = "macos"))]
pub fn is_active(_app: &AppHandle) -> bool {
    false
}

/// Gives the focus back to the app that had it.
pub fn give_back_focus(_app: &AppHandle) {
    #[cfg(target_os = "macos")]
    let _ = _app.run_on_main_thread(|| {
        let Some(marker) = objc2::MainThreadMarker::new() else { return };
        let app = objc2_app_kit::NSApplication::sharedApplication(marker);
        // Hiding is what gives the focus back. Windows such as the update question return without it.
        app.hide(None);
        app.unhideWithoutActivation();
    });
}

/// The app has no console of its own, so answers go to the one it was started from.
pub fn print(text: &str) {
    #[cfg(windows)]
    // SAFETY: fails without harm when there is no console.
    unsafe {
        use windows_sys::Win32::System::Console::{AttachConsole, GetStdHandle, STD_OUTPUT_HANDLE};
        // A file or a pipe that the answer should go to is already there.
        if GetStdHandle(STD_OUTPUT_HANDLE).is_null() {
            AttachConsole(u32::MAX);
        }
    }
    println!("{text}");
}
