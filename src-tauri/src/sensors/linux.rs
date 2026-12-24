use super::{log_once, output_of, wayland};
use crate::planner::Reading;
use std::cell::OnceCell;
use x11rb::connection::Connection as _;
use x11rb::protocol::screensaver::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;
use zbus::blocking::Connection;
use zbus::zvariant::{DynamicType, OwnedValue, Type};

thread_local! {
    static BUS: OnceCell<Option<Connection>> = const { OnceCell::new() };
}

#[derive(Default)]
pub struct System {
    x11: OnceCell<Option<(RustConnection, u32)>>,
    wayland: OnceCell<Option<wayland::Idle>>,
}

fn call<A, R>(name: &str, path: &str, interface: &str, method: &str, arguments: &A) -> Option<R>
where
    A: serde::Serialize + DynamicType,
    R: serde::de::DeserializeOwned + Type,
{
    BUS.with(|bus| {
        let bus = bus.get_or_init(|| Connection::session().ok()).as_ref()?;
        let reply = bus.call_method(Some(name), path, Some(interface), method, arguments).ok()?;
        reply.body().deserialize().ok()
    })
}

fn setting(schema: &str, key: &str) -> Option<String> {
    output_of("gsettings", &["get", schema, key])
}

impl System {
    pub fn read(&mut self) -> Reading {
        Reading { idle: self.idle(), display_in_use: is_display_in_use(), locked: is_locked() }
    }

    /// GNOME answers on Wayland and X11, Wayland on other desktops with it, and the X11 extension on
    /// the rest. On Wayland the extension only knows about input into X11 windows, so it is no help.
    fn idle(&self) -> i64 {
        let monitor = "org.gnome.Mutter.IdleMonitor";
        if let Some(idle) =
            call::<_, u64>(monitor, "/org/gnome/Mutter/IdleMonitor/Core", monitor, "GetIdletime", &())
        {
            return idle as i64;
        }
        if is_wayland() {
            return self.wayland.get_or_init(wayland::Idle::watch).as_ref().map_or(0, wayland::Idle::time);
        }
        let connection = self.x11.get_or_init(|| {
            let (connection, screen) = x11rb::connect(None).ok()?;
            let root = connection.setup().roots[screen].root;
            Some((connection, root))
        });
        connection
            .as_ref()
            .and_then(|(connection, root)| connection.screensaver_query_info(*root).ok()?.reply().ok())
            .map_or(0, |info| info.ms_since_user_input as i64)
    }

    pub fn do_not_disturb(&mut self) -> bool {
        let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().to_lowercase();
        let property = |name: &str, path: &str, interface: &str, method: &str, arguments: (&str, &str)| {
            let value: Option<OwnedValue> = call(name, path, interface, method, &arguments);
            value.and_then(|value| bool::try_from(value).ok()).unwrap_or(false)
        };
        if desktop.contains("kde") {
            let name = "org.freedesktop.Notifications";
            property(name, "/org/freedesktop/Notifications", "org.freedesktop.DBus.Properties", "Get", (name, "Inhibited"))
        } else if desktop.contains("xfce") {
            let name = "org.xfce.Xfconf";
            property(name, "/org/xfce/Xfconf", name, "GetProperty", ("xfce4-notifyd", "/do-not-disturb"))
        } else if desktop.contains("gnome") || desktop.contains("unity") {
            setting("org.gnome.desktop.notifications", "show-banners").as_deref() == Some("false")
        } else if desktop.contains("cinnamon") {
            setting("org.cinnamon.desktop.notifications", "display-notifications").as_deref() == Some("false")
        } else if desktop.contains("mate") {
            setting("org.mate.NotificationDaemon", "do-not-disturb").as_deref() == Some("true")
        } else if desktop.contains("lxqt") {
            let path = crate::paths::app_data().join("lxqt/notifications.conf");
            std::fs::read_to_string(path).unwrap_or_default().lines().any(|line| {
                line.split_once('=').is_some_and(|(key, value)| {
                    key.trim() == "doNotDisturb" && value.trim().eq_ignore_ascii_case("true")
                })
            })
        } else {
            log_once("this desktop", format!("{desktop} is not supported yet"));
            false
        }
    }
}

fn is_wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some_and(|name| !name.is_empty())
}

/// Video players and calls ask the desktop not to go idle while they play.
fn is_display_in_use() -> bool {
    const IDLE: u32 = 8;
    const CHANGE_SCREEN_SETTINGS: u32 = 4;
    let gnome = "org.gnome.SessionManager";
    let power = "org.freedesktop.PowerManagement";
    call(gnome, "/org/gnome/SessionManager", gnome, "IsInhibited", &IDLE)
        .or_else(|| {
            let name = "org.kde.Solid.PowerManagement";
            let path = "/org/kde/Solid/PowerManagement/PolicyAgent";
            call(name, path, "org.kde.Solid.PowerManagement.PolicyAgent", "HasInhibition", &CHANGE_SCREEN_SETTINGS)
        })
        .or_else(|| {
            let path = "/org/freedesktop/PowerManagement/Inhibit";
            call(power, path, "org.freedesktop.PowerManagement.Inhibit", "HasInhibit", &())
        })
        .unwrap_or(false)
}

pub fn is_locked() -> bool {
    [
        ("org.gnome.ScreenSaver", "/org/gnome/ScreenSaver"),
        ("org.freedesktop.ScreenSaver", "/org/freedesktop/ScreenSaver"),
        ("org.cinnamon.ScreenSaver", "/org/cinnamon/ScreenSaver"),
        ("org.mate.ScreenSaver", "/org/mate/ScreenSaver"),
        ("org.xfce.ScreenSaver", "/org/xfce/ScreenSaver"),
    ]
    .iter()
    .any(|(name, path)| call(name, path, name, "GetActive", &()).unwrap_or(false))
}

pub fn running_apps() -> Vec<String> {
    output_of("ps", &["-axww", "-o", "args="]).unwrap_or_default().lines().map(String::from).collect()
}

pub fn are_apps_dark() -> bool {
    setting("org.gnome.desktop.interface", "color-scheme").is_some_and(|scheme| scheme.contains("dark"))
}

/// The bar at the top of GNOME is dark even when the apps are light.
pub fn is_taskbar_dark(apps_are_dark: bool) -> bool {
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().to_lowercase();
    apps_are_dark || desktop.contains("gnome") || desktop.contains("unity")
}
