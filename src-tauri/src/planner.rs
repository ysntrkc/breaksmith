//! Decides when the next break comes. It knows nothing about windows: it gets the current time and
//! what the sensors read, and answers with events.

use crate::exclusions::{Exclusions, Rule};
use crate::dnd::DoNotDisturb;
use crate::presence::{Presence, PresenceEvent};
use crate::settings::Settings;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Mini,
    Long,
}

impl Kind {
    /// The start of the names of this kind of break's settings.
    pub fn setting(self, rest: &str) -> String {
        let start = if self == Kind::Mini { "miniBreak" } else { "longBreak" };
        format!("{start}{rest}")
    }

    pub fn name(self) -> &'static str {
        if self == Kind::Mini { "Mini" } else { "Long" }
    }

    pub fn danger(self) -> i64 {
        if self == Kind::Mini { 1 } else { 2 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Notify(Kind),
    Start(Kind),
    Finish(Kind),
    Resume,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Notify(Kind),
    Start(Kind),
    /// The time of the break is over.
    Finish(Kind),
    /// An app exclusion closes the running break without planning another one.
    Close(Kind),
    Resume,
    UpdateTray,
    AskingStarted,
    AskingFinished,
    Returned { away: i64 },
}

/// What comes next, in a form that other computers can follow.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Plan {
    Break { kind: Kind, at: i64, length: i64 },
    Pause { until: Option<i64> },
}

#[derive(Debug, Clone, PartialEq)]
struct Schedule {
    step: Step,
    planned_at: i64,
    delay: i64,
    held: bool,
    fired: bool,
}

struct Interrupted {
    schedule: Schedule,
    break_number: i64,
    postpones: i64,
}

/// What the operating system says at one moment.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Reading {
    pub idle: i64,
    pub display_in_use: bool,
    pub locked: bool,
}

pub trait Sensors {
    fn read(&mut self) -> Reading;
    fn do_not_disturb(&mut self) -> bool;
    /// A game or another app covers the whole screen. Only Windows tells.
    fn is_full_screen(&mut self) -> bool {
        false
    }
    /// The first of these commands that is running.
    fn running(&mut self, commands: &[String]) -> Option<String>;
}

pub struct Planner {
    pub break_number: i64,
    pub postpones: i64,
    pub is_paused: bool,
    schedule: Option<Schedule>,
    pollers_suspended: bool,
    interrupted: Option<Interrupted>,
    pub presence: Presence,
    pub dnd: DoNotDisturb,
    pub exclusions: Exclusions,
    /// The counter started over because the user came back or the app started, not because of a break
    /// or because somebody wanted it to. Says when the user had left, or 0.
    pub started_over: Option<i64>,
    /// When somebody used another computer that shares the counter, and if that is still so.
    pub elsewhere: Elsewhere,
    events: Vec<Event>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Elsewhere {
    pub last_present: i64,
    pub in_use: bool,
}

impl Planner {
    pub fn new(settings: &Settings, now: i64) -> Self {
        let mut planner = Self {
            break_number: 0,
            postpones: 0,
            is_paused: false,
            schedule: None,
            pollers_suspended: false,
            interrupted: None,
            presence: Presence::default(),
            dnd: DoNotDisturb::default(),
            exclusions: Exclusions::default(),
            started_over: Some(0),
            elsewhere: Elsewhere::default(),
            events: Vec::new(),
        };
        planner.start_pollers(settings, now);
        planner.next_break(settings, now);
        planner
    }

    fn start_pollers(&mut self, settings: &Settings, now: i64) {
        if settings.flag("naturalBreaks") {
            self.presence.start(now);
        }
        if settings.flag("monitorDnd") {
            self.dnd.start(now);
        }
        self.exclusions.configure(settings, now);
    }

    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    /// The moment at which `tick` has something to do.
    pub fn next_deadline(&self) -> Option<i64> {
        let schedule = self
            .schedule
            .as_ref()
            .filter(|schedule| !schedule.held && !schedule.fired)
            .map(|schedule| schedule.planned_at + schedule.delay);
        [schedule, self.presence.next_check, self.dnd.next_check, self.exclusions.next_check]
            .into_iter()
            .flatten()
            .min()
    }

    pub fn tick(&mut self, settings: &Settings, now: i64, sensors: &mut dyn Sensors) {
        if self.presence.next_check.is_some_and(|at| at <= now) {
            let events = self.presence.check(settings, now, self.is_counting(), sensors.read(), self.elsewhere);
            self.handle_presence(settings, now, events);
        }
        if self.dnd.next_check.is_some_and(|at| at <= now) {
            let is_on = self.dnd.counts(settings, now, sensors);
            if let Some(started) = self.dnd.check(settings, now, is_on) {
                self.handle_dnd(settings, now, started);
            }
        }
        if self.exclusions.next_check.is_some_and(|at| at <= now) {
            let found = sensors.running(self.exclusions.commands());
            self.check_exclusions(settings, now, found);
        }
        if let Some(schedule) = &mut self.schedule {
            if !schedule.held && !schedule.fired && schedule.planned_at + schedule.delay <= now {
                schedule.fired = true;
                self.events.push(match schedule.step {
                    Step::Notify(kind) => Event::Notify(kind),
                    Step::Start(kind) => Event::Start(kind),
                    Step::Finish(kind) => Event::Finish(kind),
                    Step::Resume => Event::Resume,
                });
            }
        }
    }

    pub fn step(&self) -> Option<Step> {
        self.schedule.as_ref().map(|schedule| schedule.step)
    }

    fn plan(&mut self, step: Step, delay: i64, now: i64) {
        self.schedule = Some(Schedule { step, planned_at: now, delay, held: false, fired: false });
    }

    fn is_in_break(&self) -> bool {
        matches!(self.step(), Some(Step::Finish(_)))
    }

    /// A break is on its way, so it can be put off.
    fn is_interruptible(&self) -> bool {
        !self.is_paused && !self.is_in_break() && self.schedule.is_some()
    }

    fn handle_presence(&mut self, settings: &Settings, now: i64, events: Vec<PresenceEvent>) {
        for event in events {
            match event {
                PresenceEvent::Away { just_left } => {
                    if !self.is_interruptible() {
                        continue;
                    }
                    if just_left {
                        self.interrupted = self.schedule.clone().map(|schedule| Interrupted {
                            schedule,
                            break_number: self.break_number,
                            postpones: self.postpones,
                        });
                    }
                    self.clear();
                    crate::info!("pausing breaks because of idle time");
                    self.events.push(Event::UpdateTray);
                }
                PresenceEvent::AskingStarted => {
                    if let Some(schedule) = &mut self.schedule {
                        schedule.held = true;
                    }
                    self.events.push(Event::AskingStarted);
                }
                PresenceEvent::AskingFinished => {
                    self.release();
                    self.events.push(Event::AskingFinished);
                }
                PresenceEvent::Returned { away } => {
                    if self.is_paused || self.is_in_break() || self.dnd.is_on {
                        continue;
                    }
                    let interrupted = self.interrupted.take();
                    self.start_over(settings, now, now - away);
                    self.interrupted = interrupted;
                    crate::info!("resuming breaks after idle time");
                    self.events.push(Event::UpdateTray);
                    self.events.push(Event::Returned { away });
                }
            }
        }
    }

    fn handle_dnd(&mut self, settings: &Settings, now: i64, started: bool) {
        if started {
            if self.is_interruptible() {
                self.clear();
                crate::info!("pausing breaks for Do Not Disturb");
                self.events.push(Event::UpdateTray);
            } else {
                // Look again at the next check, for example when the running break is over.
                self.dnd.is_on = false;
            }
        } else if !self.is_paused && !self.is_in_break() {
            self.start_over(settings, now, 0);
            crate::info!("resuming breaks for Do Not Disturb");
            self.events.push(Event::UpdateTray);
        }
    }

    fn check_exclusions(&mut self, settings: &Settings, now: i64, found: Option<String>) {
        let Some(started) = self.exclusions.check(settings, now, found.is_some()) else { return };
        let app = found.unwrap_or_default();
        match (self.exclusions.rule(), started) {
            (Rule::Pause, true) => {
                if self.is_interruptible() {
                    self.clear();
                    crate::info!("pausing breaks as 'pause' exclusion found running: '{app}'");
                } else if let (false, Some(Step::Finish(kind))) = (self.is_paused, self.step()) {
                    self.events.push(Event::Close(kind));
                    self.clear();
                    crate::info!("closing current and pausing breaks as 'pause' exclusion found running: '{app}'");
                } else {
                    self.exclusions.is_on = false;
                    return;
                }
            }
            (Rule::Resume, false) => {
                if !self.is_interruptible() {
                    self.exclusions.is_on = true;
                    return;
                }
                self.clear();
                crate::info!("pausing breaks as no 'resume' exclusion found running");
            }
            (rule, _) => {
                if self.is_paused || self.is_in_break() {
                    return;
                }
                // Resuming resets the exclusions, but this one was just found.
                self.start_over(settings, now, 0);
                if rule == Rule::Resume {
                    self.exclusions.is_on = true;
                }
                crate::info!("resuming breaks because of the app exclusion rule");
            }
        }
        self.events.push(Event::UpdateTray);
    }

    fn plan_break(&mut self, settings: &Settings, now: i64, kind: Kind, interval: i64) {
        if settings.flag(&kind.setting("Notification")) {
            let notice = settings.ms(&kind.setting("NotificationInterval"));
            self.plan(Step::Notify(kind), interval - notice, now);
        } else {
            self.plan(Step::Start(kind), interval, now);
        }
    }

    pub fn next_break(&mut self, settings: &Settings, now: i64) {
        self.postpones = 0;
        self.schedule = None;
        let interval = settings.ms("miniBreakInterval");
        match (settings.flag("miniBreak"), settings.flag("longBreak")) {
            (true, false) => self.plan_break(settings, now, Kind::Mini, interval),
            (false, true) => self.plan_break(settings, now, Kind::Long, interval * every(settings)),
            (true, true) => {
                self.break_number += 1;
                self.plan_break(settings, now, self.scheduled_kind(settings), interval);
            }
            (false, false) => {}
        }
    }

    pub fn next_break_after_notification(&mut self, settings: &Settings, now: i64) {
        let kind = self.scheduled_kind(settings);
        self.plan(Step::Start(kind), settings.ms(&kind.setting("NotificationInterval")), now);
    }

    pub fn break_started(&mut self, settings: &Settings, now: i64, kind: Kind) {
        self.plan(Step::Finish(kind), settings.ms(&kind.setting("Duration")), now);
    }

    pub fn postpone(&mut self, settings: &Settings, now: i64) {
        self.postpones += 1;
        let kind = self.scheduled_kind(settings);
        let time = settings.ms(&kind.setting("PostponeTime"));
        let notice = settings.ms(&kind.setting("NotificationInterval"));
        if time > notice {
            self.plan_break(settings, now, kind, time);
        } else {
            self.plan(Step::Start(kind), time, now);
        }
        self.events.push(Event::UpdateTray);
    }

    pub fn skip_to(&mut self, settings: &Settings, now: i64, kind: Kind, delay: i64) {
        if settings.flag("miniBreak") && settings.flag("longBreak") {
            let every = every(settings);
            match kind {
                Kind::Long => self.break_number = every,
                Kind::Mini if self.break_number % every == 0 => self.break_number = 1,
                Kind::Mini => {}
            }
        }
        self.plan(Step::Start(kind), delay.max(100), now);
        self.events.push(Event::UpdateTray);
    }

    /// "I was at my desk": brings back the counter from before the user seemed to leave.
    pub fn restore_interrupted(&mut self) {
        if !self.is_counting() {
            return;
        }
        let Some(interrupted) = self.interrupted.take() else { return };
        self.break_number = interrupted.break_number;
        self.postpones = interrupted.postpones;
        self.schedule = Some(Schedule { held: false, ..interrupted.schedule });
        crate::info!("restoring breaks from before idle time");
        self.events.push(Event::UpdateTray);
    }

    pub fn clear(&mut self) {
        self.schedule = None;
        self.break_number = 0;
        self.postpones = 0;
    }

    /// Pauses for some time, or until told otherwise.
    pub fn pause(&mut self, now: i64, duration: Option<i64>) {
        self.clear();
        self.is_paused = true;
        self.pollers_suspended = true;
        let events = self.presence.stop();
        if events.contains(&PresenceEvent::AskingFinished) {
            self.events.push(Event::AskingFinished);
        }
        self.dnd.stop();
        self.exclusions.stop();
        if let Some(duration) = duration {
            self.plan(Step::Resume, duration, now);
        }
    }

    pub fn resume(&mut self, settings: &Settings, now: i64) {
        self.interrupted = None;
        self.is_paused = false;
        self.exclusions.reset();
        self.next_break(settings, now);
        if self.pollers_suspended {
            self.pollers_suspended = false;
            self.start_pollers(settings, now);
        }
    }

    pub fn reset(&mut self, settings: &Settings, now: i64) {
        self.clear();
        self.resume(settings, now);
    }

    fn start_over(&mut self, settings: &Settings, now: i64, left: i64) {
        self.reset(settings, now);
        self.started_over = Some(left);
    }

    /// The next break or the end of the pause. Nothing during a break, or while something else than
    /// the user keeps breaks away.
    pub fn plan_ahead(&self, settings: &Settings) -> Option<Plan> {
        let end = self.schedule.as_ref().map(|schedule| schedule.planned_at + schedule.delay);
        if self.is_paused {
            return Some(Plan::Pause { until: end });
        }
        let schedule = self.schedule.as_ref()?;
        let (kind, notice) = match schedule.step {
            Step::Start(kind) => (kind, 0),
            Step::Notify(kind) => (kind, settings.ms(&kind.setting("NotificationInterval"))),
            _ => return None,
        };
        Some(Plan::Break { kind, at: end? + notice, length: schedule.delay + notice })
    }

    /// Takes over the counter of another computer.
    pub fn follow(&mut self, settings: &Settings, now: i64, plan: &Plan, break_number: i64, postpones: i64) {
        self.interrupted = None;
        self.started_over = None;
        match *plan {
            Plan::Pause { until } => self.pause(now, until.map(|until| (until - now).max(0))),
            Plan::Break { kind, at, length } => {
                self.is_paused = false;
                if std::mem::take(&mut self.pollers_suspended) {
                    self.start_pollers(settings, now);
                }
                if self.presence.join(now) {
                    self.events.push(Event::AskingFinished);
                }
                self.break_number = break_number;
                self.postpones = postpones;
                let notice = settings.ms(&kind.setting("NotificationInterval"));
                let with_notice = settings.flag(&kind.setting("Notification")) && at - notice > now;
                let (step, notice) = if with_notice { (Step::Notify(kind), notice) } else { (Step::Start(kind), 0) };
                self.plan(step, length - notice, at - length);
            }
        }
        self.events.push(Event::UpdateTray);
    }

    /// The break of this computer runs on another one that is not done with it.
    pub fn wait_for_the_end(&mut self, now: i64, kind: Kind) {
        self.plan(Step::Finish(kind), 1000, now);
    }

    /// Takes over preferences that were replaced as a whole.
    pub fn restart(&mut self, settings: &Settings, now: i64) {
        self.started_over = Some(0);
        self.clear();
        self.exclusions.configure(settings, now);
        self.use_dnd(settings, now, settings.flag("monitorDnd"));
        self.use_presence(now, settings.flag("naturalBreaks"));
        self.next_break(settings, now);
    }

    fn release(&mut self) {
        if let Some(schedule) = &mut self.schedule {
            schedule.held = false;
        }
    }

    pub fn use_presence(&mut self, now: i64, on: bool) {
        if on {
            self.presence.start(now);
        } else {
            let events = self.presence.stop();
            if events.contains(&PresenceEvent::AskingFinished) {
                self.release();
                self.events.push(Event::AskingFinished);
            }
        }
    }

    pub fn use_dnd(&mut self, settings: &Settings, now: i64, on: bool) {
        if on {
            self.dnd.start(now);
        } else {
            self.dnd.stop();
            if !self.is_paused && self.schedule.is_none() {
                self.start_over(settings, now, 0);
            }
        }
    }

    pub fn is_stopped(&self) -> bool {
        self.is_paused || self.schedule.is_none()
    }

    fn is_counting(&self) -> bool {
        !self.is_paused && matches!(self.step(), Some(Step::Notify(_) | Step::Start(_)))
    }

    pub fn is_paused_or_blocked(&self) -> bool {
        self.is_paused || (self.is_stopped() && (self.dnd.is_on || self.exclusions.is_blocking()))
    }

    pub fn scheduled_kind(&self, settings: &Settings) -> Kind {
        match (settings.flag("miniBreak"), settings.flag("longBreak")) {
            (true, true) if self.break_number % every(settings) == 0 => Kind::Long,
            (false, true) => Kind::Long,
            _ => Kind::Mini,
        }
    }

    /// Time left of the current step, also when that is a break or a pause.
    pub fn time_left(&self, now: i64) -> Option<i64> {
        self.schedule.as_ref().map(|schedule| schedule.planned_at + schedule.delay - now)
    }

    pub fn time_to_next_break(&self, settings: &Settings, now: i64) -> Option<i64> {
        let left = self.time_left(now)?;
        match self.step()? {
            Step::Start(_) => Some(left),
            Step::Notify(kind) => Some(left + settings.ms(&kind.setting("NotificationInterval"))),
            _ => None,
        }
    }

    pub fn progress(&self, settings: &Settings, now: i64) -> i64 {
        let (Some(left), Some(schedule)) =
            (self.time_to_next_break(settings, now), self.schedule.as_ref())
        else {
            return 0;
        };
        let total = left - (schedule.planned_at + schedule.delay - now) + schedule.delay;
        if total <= 0 {
            return 0;
        }
        ((1.0 - left as f64 / total as f64) * 100.0).round().clamp(0.0, 100.0) as i64
    }
}

/// Every how many breaks a long one comes.
pub fn every(settings: &Settings) -> i64 {
    settings.ms("longBreakInterval").max(0) + 1
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const MINUTE: i64 = 60_000;

    #[derive(Default)]
    struct Desk {
        reading: Reading,
        dnd: bool,
        full_screen: bool,
        apps: Vec<&'static str>,
    }

    impl Sensors for Desk {
        fn read(&mut self) -> Reading {
            self.reading
        }
        fn do_not_disturb(&mut self) -> bool {
            self.dnd
        }
        fn is_full_screen(&mut self) -> bool {
            self.full_screen
        }
        fn running(&mut self, commands: &[String]) -> Option<String> {
            commands.iter().find(|command| self.apps.contains(&command.as_str())).cloned()
        }
    }

    struct Day {
        settings: Settings,
        planner: Planner,
        desk: Desk,
        now: i64,
        events: Vec<Event>,
        is_active: bool,
    }

    impl Day {
        fn new(changes: serde_json::Value) -> Self {
            let mut all = json!({ "naturalBreaks": false, "monitorDnd": false, "longBreakInterval": 3 });
            all.as_object_mut().unwrap().extend(changes.as_object().unwrap().clone());
            let settings = Settings::for_test(all);
            let planner = Planner::new(&settings, 0);
            Self { settings, planner, desk: Desk::default(), now: 0, events: vec![], is_active: true }
        }

        /// Lets time pass and acts on events the way the app does.
        fn pass(&mut self, time: i64) {
            let end = self.now + time;
            while self.now < end {
                self.now += 100;
                self.desk.reading.idle = if self.is_active { 0 } else { self.desk.reading.idle + 100 };
                self.planner.tick(&self.settings, self.now, &mut self.desk);
                self.act();
            }
        }

        fn act(&mut self) {
            for event in self.planner.take_events() {
                match event {
                    Event::Notify(_) => self.planner.next_break_after_notification(&self.settings, self.now),
                    Event::Start(kind) => self.planner.break_started(&self.settings, self.now, kind),
                    Event::Finish(_) => self.planner.next_break(&self.settings, self.now),
                    Event::Close(_) => self.planner.clear(),
                    Event::Resume => self.planner.resume(&self.settings, self.now),
                    _ => {}
                }
                if event != Event::UpdateTray {
                    self.events.push(event);
                }
            }
        }

        fn to_next_break(&self) -> Option<i64> {
            self.planner.time_to_next_break(&self.settings, self.now)
        }

        fn starts(&self) -> Vec<Kind> {
            self.events
                .iter()
                .filter_map(|event| if let Event::Start(kind) = event { Some(*kind) } else { None })
                .collect()
        }
    }

    #[test]
    fn makes_every_4th_break_a_long_one() {
        let mut day = Day::new(json!({}));
        day.pass(130 * MINUTE);
        use Kind::*;
        assert_eq!(day.starts()[..8], [Mini, Mini, Mini, Long, Mini, Mini, Mini, Long]);
    }

    #[test]
    fn notifies_before_the_break() {
        let mut day = Day::new(json!({}));
        day.pass(9 * MINUTE + 50_000);
        assert_eq!(day.events, [Event::Notify(Kind::Mini)]);
        day.pass(10_000);
        assert_eq!(day.events, [Event::Notify(Kind::Mini), Event::Start(Kind::Mini)]);
        day.pass(20_000);
        assert_eq!(day.events.last(), Some(&Event::Finish(Kind::Mini)));
        assert_eq!(day.to_next_break(), Some(10 * MINUTE));
    }

    #[test]
    fn plans_only_long_breaks_with_the_same_rhythm() {
        let day = Day::new(json!({ "miniBreak": false }));
        assert_eq!(day.to_next_break(), Some(40 * MINUTE));
        assert_eq!(day.planner.step(), Some(Step::Notify(Kind::Long)));
    }

    #[test]
    fn postpones_a_break() {
        let mut day = Day::new(json!({}));
        day.pass(10 * MINUTE + 1000);
        assert_eq!(day.planner.step(), Some(Step::Finish(Kind::Mini)));
        day.planner.postpone(&day.settings, day.now);
        assert_eq!(day.planner.postpones, 1);
        assert_eq!(day.to_next_break(), Some(2 * MINUTE));
        assert_eq!(day.planner.step(), Some(Step::Notify(Kind::Mini)));
        day.pass(2 * MINUTE);
        assert_eq!(day.planner.break_number, 1);
        assert_eq!(day.starts(), [Kind::Mini, Kind::Mini]);
    }

    #[test]
    fn skips_to_a_break_and_keeps_the_rhythm() {
        let mut day = Day::new(json!({}));
        day.planner.skip_to(&day.settings, day.now, Kind::Long, 0);
        day.pass(200);
        assert_eq!(day.starts(), [Kind::Long]);
        day.pass(6 * MINUTE);
        assert_eq!(day.planner.scheduled_kind(&day.settings), Kind::Mini);
        day.planner.skip_to(&day.settings, day.now, Kind::Mini, 20 * MINUTE);
        assert_eq!(day.to_next_break(), Some(20 * MINUTE));
    }

    #[test]
    fn pauses_and_resumes() {
        let mut day = Day::new(json!({}));
        day.planner.pause(day.now, None);
        assert!(day.planner.is_stopped() && day.planner.is_paused_or_blocked());
        assert_eq!(day.planner.time_left(day.now), None);
        day.planner.resume(&day.settings, day.now);
        assert!(!day.planner.is_stopped());
        day.planner.pause(day.now, Some(30 * MINUTE));
        day.pass(29 * MINUTE);
        assert_eq!(day.planner.time_left(day.now), Some(MINUTE));
        day.pass(MINUTE);
        assert_eq!(day.events, [Event::Resume]);
        assert_eq!(day.to_next_break(), Some(10 * MINUTE));
    }

    #[test]
    fn shows_progress() {
        let mut day = Day::new(json!({}));
        day.pass(5 * MINUTE);
        assert_eq!(day.planner.progress(&day.settings, day.now), 50);
        day.planner.pause(day.now, None);
        assert_eq!(day.planner.progress(&day.settings, day.now), 0);
    }

    #[test]
    fn stops_in_do_not_disturb_but_not_in_a_break() {
        let mut day = Day::new(json!({ "monitorDnd": true }));
        day.desk.dnd = true;
        day.pass(3000);
        assert!(day.planner.is_stopped() && day.planner.is_paused_or_blocked());
        day.planner.reset(&day.settings, day.now);
        assert!(!day.planner.is_paused_or_blocked());
        day.desk.dnd = false;
        day.pass(3000);
        assert_eq!(day.planner.break_number, 1);
        day.pass(10 * MINUTE);
        assert_eq!(day.starts(), [Kind::Mini]);
        day.desk.dnd = true;
        day.pass(5000);
        assert_eq!(day.planner.step(), Some(Step::Finish(Kind::Mini)));
        day.pass(MINUTE);
        assert!(day.planner.is_stopped());
        day.planner.use_dnd(&day.settings, day.now, false);
        assert!(!day.planner.is_stopped());
    }

    #[test]
    fn breaks_in_a_corner_go_on_during_a_game() {
        let mut day = Day::new(json!({ "monitorDnd": true, "breakInCorner": true }));
        // Windows turns Do Not Disturb on a moment before the game fills the screen, and off after it.
        day.desk.dnd = true;
        day.pass(5000);
        day.desk.full_screen = true;
        day.pass(5 * MINUTE);
        day.desk.full_screen = false;
        day.pass(5000);
        day.desk.dnd = false;
        day.pass(5 * MINUTE);
        assert_eq!(day.starts(), [Kind::Mini]);
        day.pass(MINUTE);

        // Turned on by the user, without a game, it still holds breaks back.
        day.desk.dnd = true;
        day.pass(15_000);
        assert!(day.planner.is_stopped());
        day.desk.full_screen = true;
        day.pass(3000);
        assert!(!day.planner.is_stopped());

        // Other breaks would cover the game.
        day.settings.set("breakInCorner", json!(false));
        day.pass(3000);
        assert!(day.planner.is_stopped());
    }

    #[test]
    fn follows_app_exclusions() {
        let rule = |rule| json!({ "appExclusions": [
            { "rule": rule, "active": false, "commands": ["other"] },
            { "rule": rule, "active": true, "commands": ["game", "call"] }
        ] });
        let mut day = Day::new(rule("pause"));
        day.pass(3000);
        assert!(!day.planner.is_stopped());
        day.desk.apps = vec!["call"];
        day.pass(3000);
        assert!(day.planner.is_stopped() && day.planner.exclusions.is_blocking());
        day.desk.apps = vec![];
        day.pass(3000);
        assert!(!day.planner.is_stopped());
        day.pass(10 * MINUTE);
        day.desk.apps = vec!["game"];
        day.pass(2000);
        assert_eq!(day.events.last(), Some(&Event::Close(Kind::Mini)));
        assert!(day.planner.is_stopped());

        let mut day = Day::new(rule("resume"));
        day.pass(3000);
        assert!(day.planner.is_stopped() && day.planner.exclusions.is_blocking());
        day.desk.apps = vec!["game"];
        day.pass(3000);
        assert!(!day.planner.is_stopped());
        day.pass(3 * MINUTE);
        assert_eq!(day.planner.time_left(day.now).unwrap() / MINUTE, 6);
    }

    fn at_the_desk() -> Day {
        let mut day = Day::new(json!({ "naturalBreaks": true, "miniBreakInterval": 20 * MINUTE }));
        day.pass(20 * MINUTE + 30_000);
        day.events.clear();
        day.pass(6 * MINUTE);
        day.is_active = false;
        day
    }

    #[test]
    fn starts_over_after_leaving_the_desk() {
        let mut day = at_the_desk();
        day.pass(6 * MINUTE);
        assert_eq!(day.events, [Event::AskingStarted, Event::AskingFinished]);
        assert!(day.planner.is_stopped());
        day.is_active = true;
        day.pass(2000);
        assert!(matches!(day.events.last(), Some(Event::Returned { away }) if *away / 1000 >= 360));
        assert_eq!(day.planner.break_number, 1);
        assert!(day.to_next_break().unwrap() > 20 * MINUTE - 2000);
    }

    #[test]
    fn continues_as_if_never_stopped_when_the_user_was_at_the_desk() {
        let mut day = at_the_desk();
        let before = day.to_next_break().unwrap();
        day.pass(6 * MINUTE);
        day.is_active = true;
        day.pass(5000);
        day.planner.restore_interrupted();
        assert_eq!(day.planner.break_number, 2);
        assert_eq!(day.to_next_break(), Some(before - 6 * MINUTE - 5000));
    }

    #[test]
    fn starts_the_break_that_was_missed_meanwhile() {
        let mut day = at_the_desk();
        day.pass(40 * MINUTE);
        day.is_active = true;
        day.pass(3000);
        day.events.clear();
        day.planner.restore_interrupted();
        day.pass(100);
        assert_eq!(day.events, [Event::Notify(Kind::Mini)]);
    }

    #[test]
    fn holds_a_break_that_comes_due_while_asking() {
        let mut day = Day::new(json!({ "naturalBreaks": true, "miniBreakInterval": 5 * MINUTE + 20_000 }));
        day.is_active = false;
        day.pass(5 * MINUTE + 15_000);
        assert_eq!(day.events, [Event::AskingStarted]);
        day.is_active = true;
        day.pass(1000);
        assert_eq!(day.events, [Event::AskingStarted, Event::AskingFinished, Event::Notify(Kind::Mini)]);
    }

    #[test]
    fn does_not_restore_a_counter_after_a_pause() {
        let mut day = at_the_desk();
        day.pass(6 * MINUTE);
        day.is_active = true;
        day.pass(3000);
        day.planner.pause(day.now, None);
        day.planner.resume(&day.settings, day.now);
        day.planner.restore_interrupted();
        assert_eq!(day.planner.break_number, 1);
        assert_eq!(day.to_next_break(), Some(20 * MINUTE));
    }
}
