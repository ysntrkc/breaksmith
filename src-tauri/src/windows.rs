//! Makes the windows. Pages get their texts and preferences before they start.

use crate::monitors::{self, Area, Monitors};
use crate::platform;
use crate::settings::Settings;
use serde_json::{json, Value};
use tauri::webview::Color;
use tauri::{AppHandle, Manager, Theme, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

const BRIDGE: &str = include_str!("../generated/bridge.js");

pub const PREFERENCES: &str = "preferences";
pub const WELCOME: &str = "welcome";
/// The small window in the corner that asks if the user is at the desk.
pub const PRESENCE: &str = "presence";
pub const UPDATE: &str = "update";
/// Never seen: it only makes the system prepare its web view.
pub const WARM_UP: &str = "warm-up";

pub struct Look<'a> {
    pub settings: &'a Settings,
    pub locale: &'a Value,
}

pub fn theme(settings: &Settings) -> Option<Theme> {
    match settings.text("themeSource") {
        "dark" => Some(Theme::Dark),
        "light" => Some(Theme::Light),
        _ => None,
    }
}

pub fn is_dark(settings: &Settings) -> bool {
    theme(settings).map_or_else(crate::sensors::are_apps_dark, |theme| theme == Theme::Dark)
}

pub fn caption_color(settings: &Settings) -> Color {
    if is_dark(settings) { Color(0x13, 0x17, 0x1a, 255) } else { Color(0xe4, 0xe8, 0xeb, 255) }
}

impl Look<'_> {
    fn builder<'a>(&self, app: &'a AppHandle, label: &str, page: &str) -> WebviewWindowBuilder<'a, tauri::Wry, AppHandle> {
        let mut start = self.locale.clone();
        start["platform"] = json!(platform::NAME);
        start["version"] = json!(env!("CARGO_PKG_VERSION"));
        start["portable"] = json!(crate::paths::is_portable());
        start["system"] = json!(format!("WebView {}", tauri::webview_version().unwrap_or_default()));
        start["settings"] = json!(self.settings.all());
        WebviewWindowBuilder::new(app, label, WebviewUrl::App(page.into()))
            .initialization_script(format!("window.__APP__ = {start};\n{BRIDGE}"))
            .title("Breaksmith")
            .theme(theme(self.settings))
            .data_directory(crate::paths::web_view_data())
            .visible(false)
    }

    pub fn preferences(&self, app: &AppHandle, monitors: &Monitors, section: &str) -> tauri::Result<WebviewWindow> {
        let height = monitors.get(monitors.current).map_or(830.0, |monitor| {
            (monitor.work_area().size.height as f64 / monitor.scale_factor() * 0.9).round().min(830.0)
        });
        let hash = if section.is_empty() { String::new() } else { format!("#{section}") };
        let window = self
            .builder(app, PREFERENCES, &format!("preferences.html{hash}"))
            .inner_size(980.0, height)
            .min_inner_size(720.0, 420.0)
            .background_color(caption_color(self.settings))
            .build()?;
        self.center(&window, monitors, (980.0, height));
        platform::color_caption(&window, is_dark(self.settings));
        Ok(window)
    }

    pub fn welcome(&self, app: &AppHandle, monitors: &Monitors) -> tauri::Result<WebviewWindow> {
        let window = self.builder(app, WELCOME, "welcome.html").inner_size(1000.0, 750.0).build()?;
        self.center(&window, monitors, (1000.0, 750.0));
        Ok(window)
    }

    pub fn warm_up(&self, app: &AppHandle) -> tauri::Result<WebviewWindow> {
        self.builder(app, WARM_UP, "presence.html?state=asking").skip_taskbar(true).focused(false).build()
    }

    fn center(&self, window: &WebviewWindow, monitors: &Monitors, (width, height): (f64, f64)) {
        let Some(monitor) = monitors.get(monitors.current) else { return };
        let units = if cfg!(target_os = "macos") { 1.0 } else { monitor.scale_factor() };
        // The title bar comes on top of the size.
        let area = monitors::area(monitor).centered(width * units, (height + 32.0) * units);
        monitors::move_to(window, area);
    }

    /// A small window in the bottom right corner that takes no focus.
    pub fn corner(&self, app: &AppHandle, monitors: &Monitors, label: &str, page: &str) -> tauri::Result<WebviewWindow> {
        // Closing takes a moment, so a window that is still there shows the new page itself.
        if let Some(window) = app.get_webview_window(label) {
            window.eval(format!("location.replace({})", serde_json::json!(page)))?;
            return Ok(window);
        }
        let (width, height) = (400.0, 210.0);
        let color = if is_dark(self.settings) { Color(0x1C, 0x21, 0x26, 255) } else { Color(255, 255, 255, 255) };
        let builder = self
            .builder(app, label, page)
            .inner_size(width, height)
            .decorations(false)
            .resizable(false)
            .skip_taskbar(true)
            .always_on_top(true)
            .visible_on_all_workspaces(true)
            .focused(false)
            .focusable(false)
            .accept_first_mouse(true)
            .background_color(color);
        // GTK gives a window that is not resizable the height it likes, but it keeps to limits.
        #[cfg(target_os = "linux")]
        let builder = builder.resizable(true).min_inner_size(width, height).max_inner_size(width, height);
        let window = builder.build()?;
        if let Some(monitor) = monitors.get(monitors.current) {
            monitors::place(&window, monitors::corner(monitor, width, height, 16.0));
        }
        Ok(window)
    }

    pub fn rest(&self, app: &AppHandle, label: &str, page: &str, color: &str, area: Area) -> tauri::Result<WebviewWindow> {
        let settings = self.settings;
        let is_regular = settings.flag("showBreaksAsRegularWindows");
        let is_blurred = settings.flag("blurredBackground") && cfg!(target_os = "macos");
        let is_transparent = !is_regular && (settings.flag("transparentMode") || is_blurred);
        let [_, red, green, blue] = u32::from_str_radix(color.trim_start_matches('#'), 16).unwrap_or(0x1D1F21).to_be_bytes();
        let mut builder = self
            .builder(app, label, page)
            .resizable(false)
            .decorations(is_regular)
            .shadow(is_regular)
            .skip_taskbar(!is_regular)
            .always_on_top(!is_regular)
            .focused(is_regular)
            .focusable(is_regular)
            .accept_first_mouse(true)
            .visible_on_all_workspaces(true)
            .transparent(is_transparent);
        if !is_transparent {
            builder = builder.background_color(Color(red, green, blue, 255));
        }
        #[cfg(target_os = "macos")]
        if is_blurred {
            use tauri::window::{Effect, EffectState, EffectsBuilder};
            builder = builder.effects(
                EffectsBuilder::new().effect(Effect::HudWindow).state(EffectState::Active).build(),
            );
        }
        let window = builder.build()?;
        monitors::place(&window, area);
        // Only a window that is marked as full screen gets above the bars of a Linux desktop.
        if cfg!(target_os = "linux") && !is_regular && settings.flag("fullscreen") {
            window.set_fullscreen(true)?;
        }
        Ok(window)
    }
}

pub fn close(app: &AppHandle, label: &str) {
    if let Some(window) = app.get_webview_window(label) {
        let _ = window.destroy();
    }
}
