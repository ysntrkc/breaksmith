//! Idle time on Wayland desktops other than GNOME, such as KDE. Wayland tells no app how long the
//! user has been idle, only when a chosen time without input has passed and when input is back.
//! While a video or call keeps the screen on, the desktop says nothing, as if there was input.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::{wl_registry::WlRegistry, wl_seat::WlSeat};
use wayland_client::{delegate_noop, Connection, Dispatch, QueueHandle};
use wayland_protocols::ext::idle_notify::v1::client::{
    ext_idle_notification_v1::{Event, ExtIdleNotificationV1},
    ext_idle_notifier_v1::ExtIdleNotifierV1,
};

const NOTICE_AFTER: Duration = Duration::from_secs(1);

/// Since when there is no input.
type Since = Arc<Mutex<Option<Instant>>>;

struct Listener(Since);

impl Dispatch<ExtIdleNotificationV1, ()> for Listener {
    fn event(
        listener: &mut Self, _: &ExtIdleNotificationV1, event: Event, _: &(), _: &Connection, _: &QueueHandle<Self>,
    ) {
        *listener.0.lock().unwrap() = match event {
            Event::Idled => Instant::now().checked_sub(NOTICE_AFTER),
            _ => None,
        };
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for Listener {
    fn event(
        _: &mut Self, _: &WlRegistry, _: <WlRegistry as wayland_client::Proxy>::Event,
        _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(Listener: ignore WlSeat);
delegate_noop!(Listener: ExtIdleNotifierV1);

pub struct Idle(Since);

impl Idle {
    /// None if the desktop does not offer this.
    pub fn watch() -> Option<Self> {
        let connection = Connection::connect_to_env().ok()?;
        let (globals, mut queue) = registry_queue_init::<Listener>(&connection).ok()?;
        let handle = queue.handle();
        let seat: WlSeat = globals.bind(&handle, 1..=1, ()).ok()?;
        let notifier: ExtIdleNotifierV1 = globals.bind(&handle, 1..=1, ()).ok()?;
        notifier.get_idle_notification(NOTICE_AFTER.as_millis() as u32, &seat, &handle, ());
        let since = Since::default();
        let mut listener = Listener(since.clone());
        std::thread::spawn(move || {
            while queue.blocking_dispatch(&mut listener).is_ok() {}
            // Without news, nobody may count as away.
            *listener.0.lock().unwrap() = None;
        });
        Some(Self(since))
    }

    pub fn time(&self) -> i64 {
        self.0.lock().unwrap().map_or(0, |since| since.elapsed().as_millis() as i64)
    }
}
