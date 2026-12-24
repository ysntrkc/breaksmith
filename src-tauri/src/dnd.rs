//! Breaks wait while the system is in Do Not Disturb.

use crate::settings::Settings;

#[derive(Default)]
pub struct DoNotDisturb {
    pub is_on: bool,
    pub next_check: Option<i64>,
}

impl DoNotDisturb {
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
