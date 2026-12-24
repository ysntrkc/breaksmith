//! Makes the windows. Pages get their texts and preferences before they start.

use crate::monitors::{self, Area, Monitors};
use crate::platform;
use crate::settings::Settings;
use serde_json::{json, Value};
use tauri::webview::Color;
use tauri::{AppHandle, Manager, Monitor, Theme, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

const BRIDGE: &str = include_str!("../generated/bridge.js");

pub const PREFERENCES: &str = "preferences";
pub const WELCOME: &str = "welcome";
/// The small window in the corner that asks if the user is at the desk.
pub const PRESENCE: &str = "presence";
pub const UPDATE: &str = "update";
/// Never seen: it only makes the system prepare its web view.
pub const WARM_UP: &str = "warm-up";

/// The size of a break in a corner of the screen.
const CORNER_BREAK: (f64, f64) = (420.0, 230.0);
const MARGIN: f64 = 16.0;
/// Pages round their corners themselves, see break.css. The blur behind them has to follow.
#[cfg(target_os = "macos")]
const RADIUS: f64 = 24.0;

/// How a break is shown. It stays that way when the preferences change during the break.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    pub in_corner: bool,
    pub is_full: bool,
    pub is_regular: bool,
    pub is_rounded: bool,
}

impl Style {
    pub fn read(settings: &Settings) -> Self {
        let in_corner = settings.flag("breakInCorner");
        // A regular window takes the focus, which a break in a corner must not do.
        let is_regular = !in_corner && settings.flag("showBreaksAsRegularWindows");
        let is_full = !in_corner && settings.flag("fullscreen");
        // The system draws the frame of a regular window.
        let is_rounded = !is_full && !is_regular && settings.flag("roundedBreakWindow");
        Self { in_corner, is_full, is_regular, is_rounded }
    }

    fn page(self, page: &str, is_blank: bool) -> String {
        let query: Vec<String> = [("blank", is_blank), ("corner", self.in_corner), ("rounded", self.is_rounded)]
            .into_iter()
            .filter(|(_, is_on)| *is_on)
            .map(|(name, _)| format!("{name}=1"))
            .collect();
        if query.is_empty() { page.into() } else { format!("{page}?{}", query.join("&")) }
    }
}

/// One window of a break.
pub struct Rest<'a> {
    pub label: &'a str,
    pub page: &'a str,
    pub color: &'a str,
    pub style: Style,
    pub is_blank: bool,
}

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

    /// Small windows share the corner that the user chose for breaks.
    fn chosen_corner(&self) -> &str {
        if self.settings.flag("breakInCorner") { self.settings.text("breakCorner") } else { "" }
    }

    /// A small window in a corner that takes no focus.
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
            monitors::place(&window, monitors::corner(monitor, self.chosen_corner(), width, height, MARGIN));
        }
        Ok(window)
    }

    /// Where a break goes on a monitor.
    pub fn rest_area(&self, monitor: &Monitor, style: Style) -> Area {
        let whole = monitors::area(monitor);
        if style.in_corner {
            let (width, height) = CORNER_BREAK;
            monitors::corner(monitor, self.chosen_corner(), width, height, MARGIN)
        } else if style.is_full {
            whole
        } else {
            let share = |name: &str| self.settings.number(name).clamp(0.1, 1.0);
            whole.centered(whole.width * share("breakWindowWidth"), whole.height * share("breakWindowHeight"))
        }
    }

    pub fn rest(&self, app: &AppHandle, rest: Rest, monitor: &Monitor) -> tauri::Result<WebviewWindow> {
        let settings = self.settings;
        let Rest { label, page, color, style, is_blank } = rest;
        let is_regular = style.is_regular;
        let is_blurred = settings.flag("blurredBackground") && cfg!(target_os = "macos");
        let is_transparent = !is_regular && (settings.flag("transparentMode") || is_blurred || style.is_rounded);
        let [_, red, green, blue] = u32::from_str_radix(color.trim_start_matches('#'), 16).unwrap_or(0x1D1F21).to_be_bytes();
        let mut builder = self
            .builder(app, label, &style.page(page, is_blank))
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
            let radius = if style.is_rounded { RADIUS } else { 0.0 };
            builder = builder.effects(
                EffectsBuilder::new().effect(Effect::HudWindow).state(EffectState::Active).radius(radius).build(),
            );
        }
        #[cfg(target_os = "linux")]
        if style.in_corner {
            let (width, height) = CORNER_BREAK;
            builder = builder.resizable(true).min_inner_size(width, height).max_inner_size(width, height);
        }
        let window = builder.build()?;
        monitors::place(&window, self.rest_area(monitor, style));
        // Only a window that is marked as full screen gets above the bars of a Linux desktop.
        if cfg!(target_os = "linux") && !is_regular && style.is_full {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn page(changes: Value) -> String {
        Style::read(&Settings::for_test(changes)).page("miniBreak.html", false)
    }

    #[test]
    fn shows_breaks_the_way_the_settings_say() {
        assert_eq!(page(json!({})), "miniBreak.html");
        assert_eq!(page(json!({ "roundedBreakWindow": true })), "miniBreak.html?rounded=1");
        assert_eq!(page(json!({ "roundedBreakWindow": true, "fullscreen": true })), "miniBreak.html");
        assert_eq!(page(json!({ "roundedBreakWindow": true, "showBreaksAsRegularWindows": true })), "miniBreak.html");
        let corner = json!({ "breakInCorner": true, "fullscreen": true, "showBreaksAsRegularWindows": true });
        let style = Style::read(&Settings::for_test(corner));
        assert_eq!(style, Style { in_corner: true, is_full: false, is_regular: false, is_rounded: false });
        assert_eq!(style.page("longBreak.html", false), "longBreak.html?corner=1");
        assert_eq!(page(json!({ "breakInCorner": true, "roundedBreakWindow": true })), "miniBreak.html?corner=1&rounded=1");
    }
}
