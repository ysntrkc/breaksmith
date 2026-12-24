//! "Are you at your desk?": tells a person who left from one who watches a video or reads.

use crate::planner::{Elsewhere, Reading};
use crate::settings::Settings;

const ASKING_CHECK_INTERVAL: i64 = 500;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum State {
    #[default]
    Present,
    Asking {
        since: i64,
    },
    Away,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PresenceEvent {
    AskingStarted,
    AskingFinished,
    Away { just_left: bool },
    Returned { away: i64 },
}

#[derive(Default)]
pub struct Presence {
    state: State,
    last_present: i64,
    last_idle: i64,
    pub next_check: Option<i64>,
}

impl Presence {
    pub fn start(&mut self, now: i64) {
        if self.next_check.is_some() {
            return;
        }
        *self = Self { state: State::Present, last_present: now, last_idle: 0, next_check: Some(now) };
        crate::info!("starting Idle time monitoring");
    }

    pub fn stop(&mut self) -> Vec<PresenceEvent> {
        let mut events = vec![];
        if self.next_check.take().is_some() {
            self.stop_asking(&mut events);
            self.state = State::Present;
            crate::info!("stopping Idle time monitoring");
        }
        events
    }

    /// The user went on at another computer. Returns true if this one was asking.
    pub fn join(&mut self, now: i64) -> bool {
        let was_asking = matches!(self.state, State::Asking { .. });
        self.state = State::Present;
        self.last_present = now;
        was_asking
    }

    pub fn is_away(&self) -> bool {
        self.state == State::Away
    }

    fn stop_asking(&mut self, events: &mut Vec<PresenceEvent>) {
        if matches!(self.state, State::Asking { .. }) {
            self.state = State::Present;
            events.push(PresenceEvent::AskingFinished);
        }
    }

    fn leave(&mut self, events: &mut Vec<PresenceEvent>) {
        self.stop_asking(events);
        self.state = State::Away;
        events.push(PresenceEvent::Away { just_left: true });
    }

    pub fn check(
        &mut self,
        settings: &Settings,
        now: i64,
        is_counting: bool,
        reading: Reading,
        elsewhere: Elsewhere,
    ) -> Vec<PresenceEvent> {
        let mut events = vec![];
        self.look(settings, now, is_counting, reading, elsewhere, &mut events);
        self.next_check = Some(now + match self.state {
            State::Asking { .. } => ASKING_CHECK_INTERVAL,
            _ => settings.ms("naturalBreaksCheckInterval").max(ASKING_CHECK_INTERVAL),
        });
        events
    }

    fn look(
        &mut self,
        settings: &Settings,
        now: i64,
        is_counting: bool,
        reading: Reading,
        elsewhere: Elsewhere,
        events: &mut Vec<PresenceEvent>,
    ) {
        let had_input = reading.idle < self.last_idle;
        self.last_idle = reading.idle;

        if self.state == State::Away {
            if had_input {
                events.push(PresenceEvent::Returned { away: now - self.last_present });
                self.state = State::Present;
                self.last_present = now;
            } else {
                events.push(PresenceEvent::Away { just_left: false });
            }
            return;
        }

        if reading.display_in_use {
            self.stop_asking(events);
            self.last_present = now;
            return;
        }

        // Going to another computer is not leaving. Its last moment counts as one of this computer.
        self.last_present = self.last_present.max(elsewhere.last_present.min(now));
        if elsewhere.in_use {
            self.stop_asking(events);
            return;
        }

        // A running break hides the question, but says nothing about the user being here.
        if !is_counting {
            self.stop_asking(events);
            return;
        }

        if let State::Asking { since } = self.state {
            if had_input {
                crate::info!("user is still here");
                self.stop_asking(events);
                self.last_present = now;
            } else if reading.locked || now - since >= settings.ms("naturalBreaksAnswerTime") {
                self.leave(events);
            }
            return;
        }

        self.last_present = self.last_present.max(now - reading.idle);
        if now - self.last_present > settings.ms("naturalBreaksInactivityResetTime") {
            if settings.flag("naturalBreaksAsk") && !reading.locked {
                self.state = State::Asking { since: now };
                crate::info!("asking if the user is still here");
                events.push(PresenceEvent::AskingStarted);
            } else {
                self.leave(events);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::PresenceEvent::*;
    use super::*;
    use serde_json::json;

    const MINUTE: i64 = 60_000;

    struct Desk {
        settings: Settings,
        presence: Presence,
        reading: Reading,
        elsewhere: Elsewhere,
        is_counting: bool,
        now: i64,
        events: Vec<PresenceEvent>,
    }

    impl Desk {
        fn new(settings: serde_json::Value) -> Self {
            let mut presence = Presence::default();
            presence.start(0);
            Self {
                settings: Settings::for_test(settings),
                presence,
                reading: Reading::default(),
                elsewhere: Elsewhere::default(),
                is_counting: true,
                now: 0,
                events: vec![],
            }
        }

        fn pass(&mut self, time: i64, is_idle: bool) {
            let end = self.now + time;
            while self.now < end {
                self.now += 500;
                self.reading.idle = if is_idle { self.reading.idle + 500 } else { 0 };
                let events =
                    self.presence.check(&self.settings, self.now, self.is_counting, self.reading, self.elsewhere);
                self.events.extend(events.iter().filter(|event| **event != Away { just_left: false }));
            }
        }
    }

    #[test]
    fn asks_after_5_minutes_and_keeps_counting_when_there_is_input() {
        let mut desk = Desk::new(json!({}));
        desk.pass(5 * MINUTE, true);
        assert_eq!(desk.events, []);
        desk.pass(10_000, true);
        assert_eq!(desk.events, [AskingStarted]);
        desk.pass(500, false);
        assert_eq!(desk.events, [AskingStarted, AskingFinished]);
        assert!(!desk.presence.is_away());
    }

    #[test]
    fn counts_a_break_when_nobody_answers_until_the_next_input() {
        let mut desk = Desk::new(json!({}));
        desk.pass(5 * MINUTE + 19_000, true);
        assert!(!desk.presence.is_away());
        desk.pass(5 * MINUTE, true);
        assert!(desk.presence.is_away());
        desk.pass(500, false);
        assert_eq!(desk.events, [
            AskingStarted, AskingFinished, Away { just_left: true },
            Returned { away: 10 * MINUTE + 19_500 }
        ]);
    }

    #[test]
    fn does_not_ask_during_a_video_and_waits_5_minutes_after_it() {
        let mut desk = Desk::new(json!({}));
        desk.reading.display_in_use = true;
        desk.pass(60 * MINUTE, true);
        desk.reading.display_in_use = false;
        desk.pass(4 * MINUTE, true);
        assert_eq!(desk.events, []);
        desk.pass(MINUTE + 1000, true);
        assert_eq!(desk.events, [AskingStarted]);
    }

    #[test]
    fn asks_only_while_a_break_is_being_counted_down() {
        let mut desk = Desk::new(json!({}));
        desk.pass(4 * MINUTE, true);
        desk.is_counting = false;
        desk.pass(2 * MINUTE, true);
        assert_eq!(desk.events, []);
        desk.is_counting = true;
        desk.pass(500, true);
        assert_eq!(desk.events, [AskingStarted]);
        desk.is_counting = false;
        desk.pass(MINUTE, true);
        assert_eq!(desk.events, [AskingStarted, AskingFinished]);
    }

    #[test]
    fn does_not_ask_on_the_lock_screen_or_when_turned_off() {
        let mut desk = Desk::new(json!({}));
        desk.reading.locked = true;
        desk.pass(5 * MINUTE + 1000, true);
        assert_eq!(desk.events, [Away { just_left: true }]);
        let mut desk = Desk::new(json!({ "naturalBreaksAsk": false }));
        desk.pass(5 * MINUTE + 1000, true);
        assert_eq!(desk.events, [Away { just_left: true }]);
    }

    #[test]
    fn counts_from_the_last_moment_at_any_computer() {
        let mut desk = Desk::new(json!({}));
        desk.elsewhere = Elsewhere { last_present: 60 * MINUTE, in_use: true };
        desk.pass(62 * MINUTE, true);
        assert_eq!(desk.events, []);
        desk.elsewhere.in_use = false;
        desk.pass(3 * MINUTE, true);
        assert_eq!(desk.events, []);
        desk.pass(5000, true);
        assert_eq!(desk.events, [AskingStarted]);
        desk.elsewhere = Elsewhere { last_present: 65 * MINUTE, in_use: true };
        desk.pass(500, true);
        assert_eq!(desk.events, [AskingStarted, AskingFinished]);
    }

    #[test]
    fn stops_asking_when_monitoring_stops() {
        let mut desk = Desk::new(json!({}));
        desk.pass(5 * MINUTE + 5000, true);
        assert_eq!(desk.presence.stop(), [AskingFinished]);
        assert_eq!(desk.presence.next_check, None);
    }
}
