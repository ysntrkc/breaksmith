//! Breaks wait while the system is in Do Not Disturb.

use crate::planner::Sensors;
use crate::settings::Settings;

#[derive(Default)]
pub struct DoNotDisturb {
    pub is_on: bool,
    pub next_check: Option<i64>,
    /// Since when it is on without a full screen app, see `counts`.
    on_since: Option<i64>,
}

/// Windows turns Do Not Disturb on for games, and not at the same moment as they go to full screen.
const SETTLING_TIME: i64 = 10_000;

impl DoNotDisturb {
    /// Whether breaks have to wait. A break in a corner is made for games and other full screen apps,
    /// so it does not wait for the Do Not Disturb that Windows turns on because of them.
    pub fn counts(&mut self, settings: &Settings, now: i64, sensors: &mut dyn Sensors) -> bool {
        let is_on = sensors.do_not_disturb();
        if !is_on || !settings.flag("breakInCorner") {
            self.on_since = None;
            return is_on;
        }
        if sensors.is_full_screen() {
            self.on_since = None;
            return false;
        }
        self.is_on || now - *self.on_since.get_or_insert(now) >= SETTLING_TIME
    }

    pub fn start(&mut self, now: i64) {
        if self.next_check.is_none() {
            self.next_check = Some(now);
            crate::info!("starting Do Not Disturb monitoring");
        }
    }

    pub fn stop(&mut self) {
        if self.next_check.take().is_some() {
            self.is_on = false;
            crate::info!("stopping Do Not Disturb monitoring");
        }
    }

    /// Tells whether it was just turned on or off.
    pub fn check(&mut self, settings: &Settings, now: i64, is_on: bool) -> Option<bool> {
        self.next_check = Some(now + settings.ms("monitorDndCheckInterval").max(500));
        let changed = is_on != self.is_on;
        self.is_on = is_on;
        changed.then_some(is_on)
    }
}
