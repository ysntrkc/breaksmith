//! One break counter for all computers with the same code.
//!
//! Every computer runs its own planner, so breaks also come without a connection. Whenever something
//! happens to a counter (a break ends, somebody postpones, pauses and so on), that computer publishes
//! its plan and the others follow it. The latest thing that happened counts.
//!
//! A counter that only started over, because the app started or the user came back, does not count as
//! something that happened until it is clear that nobody goes on counting at another computer.

use crate::planner::{Elsewhere, Plan, Planner, Reading};
use crate::settings::Settings;
use crate::sync::code;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Plans that differ by less are the same.
const TOLERANCE: i64 = 2000;
/// How often a computer in use says so, and for how long the others believe it.
const TELL_EVERY: i64 = 60_000;
const BELIEVE_FOR: i64 = 150_000;
/// How often the server learns that somebody is there, for computers that start later.
const SEEN_EVERY: i64 = 120_000;
/// A break that should be over for longer was not published by anybody.
const LATE: i64 = 60_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Timer {
    pub plan: Plan,
    pub break_number: i64,
    pub postpones: i64,
    /// The same on all computers, so that the statistics count the break once.
    pub break_id: String,
    /// When something last happened to the counter, and on which computer.
    pub changed: i64,
    pub by: String,
    /// When somebody was last at one of the computers, and at which one.
    pub seen: i64,
    pub seen_by: String,
}

impl Timer {
    fn is_same(&self, other: &Timer) -> bool {
        self.changed == other.changed && self.by == other.by
    }

    /// A break that began also is something that happened, if anybody was there.
    fn rank(&self, now: i64) -> (i64, &str) {
        let began = match self.plan {
            Plan::Break { at, .. } if at <= now && at <= self.seen => at,
            _ => 0,
        };
        (self.changed.max(began), &self.by)
    }

    /// Times on other computers and the server differ. The server's clock is the common one.
    pub fn shifted(&self, by: i64) -> Self {
        let plan = match self.plan {
            Plan::Break { kind, at, length } => Plan::Break { kind, at: at + by, length },
            Plan::Pause { until } => Plan::Pause { until: until.map(|until| until + by) },
        };
        Self { plan, changed: self.changed + by, seen: self.seen + by, ..self.clone() }
    }
}

fn is_about_the_same(one: &Plan, other: &Plan) -> bool {
    match (one, other) {
        (Plan::Break { kind, at, .. }, Plan::Break { kind: other_kind, at: other_at, .. }) => {
            kind == other_kind && (at - other_at).abs() < TOLERANCE
        }
        (Plan::Pause { until: Some(until) }, Plan::Pause { until: Some(other) }) => {
            (until - other).abs() < TOLERANCE
        }
        (one, other) => one == other,
    }
}

/// What a computer says about itself while it is connected.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Presence {
    pub last_present: i64,
    pub in_use: bool,
    /// A break is on its screen.
    pub in_break: bool,
}

struct Computer {
    presence: Presence,
    is_connected: bool,
    told: i64,
}

impl Computer {
    fn knows(&self, now: i64) -> bool {
        self.is_connected && now - self.told < BELIEVE_FOR
    }
}

pub struct Group {
    device: String,
    pub mine: Option<Timer>,
    pub theirs: Option<Timer>,
    /// The server's latest news are here.
    pub is_connected: bool,
    /// The counter started over then, after the user left at the second time.
    started_over: Option<(i64, i64)>,
    /// A break passed that this computer did not show, so it does not know how it ended.
    went_on_alone: bool,
    me: Presence,
    last_told: Option<(i64, Presence)>,
    others: HashMap<String, Computer>,
}

impl Group {
    pub fn new(device: String, theirs: Option<Timer>) -> Self {
        Self {
            device,
            mine: None,
            theirs,
            is_connected: false,
            started_over: None,
            went_on_alone: false,
            me: Presence::default(),
            last_told: None,
            others: HashMap::new(),
        }
    }

    // Who is where

    /// What the sensors of this computer say.
    pub fn look(&mut self, settings: &Settings, now: i64, reading: Reading) {
        let is_active = reading.display_in_use || reading.idle < settings.ms("naturalBreaksInactivityResetTime");
        let last_present = if reading.display_in_use { now } else { now - reading.idle };
        self.me = Presence {
            last_present: if reading.locked { self.me.last_present } else { self.me.last_present.max(last_present) },
            in_use: is_active && !reading.locked,
            ..self.me
        };
    }

    pub fn set_in_break(&mut self, in_break: bool) {
        self.me.in_break = in_break;
    }

    /// Something to tell the others, if there is any news.
    pub fn news(&mut self, now: i64) -> Option<Presence> {
        if !self.is_connected || !self.others.values().any(|other| other.is_connected) {
            return None;
        }
        let is_known = self.last_told.is_some_and(|(told, presence)| {
            let is_same = (presence.in_use, presence.in_break) == (self.me.in_use, self.me.in_break);
            is_same && (now - told < TELL_EVERY || !(self.me.in_use || self.me.in_break))
        });
        if is_known {
            return None;
        }
        self.last_told = Some((now, self.me));
        Some(self.me)
    }

    pub fn joined(&mut self, now: i64, device: &str) {
        let last_present = self.others.get(device).map_or(0, |other| other.presence.last_present);
        let presence = Presence { last_present, ..Presence::default() };
        self.others.insert(device.into(), Computer { presence, is_connected: true, told: now });
        // The new one does not know about this computer yet.
        self.last_told = None;
    }

    pub fn left(&mut self, device: &str) {
        if let Some(other) = self.others.get_mut(device) {
            other.is_connected = false;
        }
    }

    pub fn told(&mut self, now: i64, device: &str, presence: Presence) {
        let presence = Presence { last_present: presence.last_present.min(now), ..presence };
        self.others.insert(device.into(), Computer { presence, is_connected: true, told: now });
    }

    pub fn disconnected(&mut self) {
        self.is_connected = false;
        self.others.values_mut().for_each(|other| other.is_connected = false);
    }

    pub fn connected_computers(&self) -> usize {
        self.others.values().filter(|other| other.is_connected).count()
    }

    pub fn elsewhere(&self, now: i64) -> Elsewhere {
        Elsewhere {
            last_present: self.others.values().map(|other| other.presence.last_present).max().unwrap_or(0),
            in_use: self.others.values().any(|other| other.knows(now) && other.presence.in_use),
        }
    }

    /// When somebody was last at another computer, as far as this one or the server knows.
    pub fn last_seen_elsewhere(&self, now: i64) -> i64 {
        let theirs = self.theirs.as_ref().filter(|theirs| theirs.seen_by != self.device);
        theirs.map_or(0, |theirs| theirs.seen).max(self.elsewhere(now).last_present)
    }

    /// Breaks come where the user is. If nobody knows where that is, they come everywhere.
    pub fn shows_breaks(&self, now: i64) -> bool {
        self.me.in_use || !self.elsewhere(now).in_use
    }

    pub fn is_break_elsewhere(&self, now: i64) -> bool {
        self.others.values().any(|other| other.knows(now) && other.presence.in_break)
    }

    // The counter

    /// The time of a break that this computer did not show is over.
    pub fn went_on_alone(&mut self) {
        self.went_on_alone = true;
    }

    pub fn break_id(&self) -> Option<String> {
        self.mine.as_ref().map(|timer| timer.break_id.clone())
    }

    /// Somebody goes on with the counter at another computer since the user left this one.
    pub fn is_going_on(&self, settings: &Settings, now: i64, left: i64) -> bool {
        self.is_connected && self.theirs.as_ref().is_some_and(|theirs| self.is_alive(theirs, settings, now, left))
    }

    fn is_alive(&self, theirs: &Timer, settings: &Settings, now: i64, left: i64) -> bool {
        let elsewhere = self.elsewhere(now);
        let last_seen = self.last_seen_elsewhere(now);
        let is_recent = now - last_seen < settings.ms("naturalBreaksInactivityResetTime") && last_seen > left;
        let is_continued = elsewhere.in_use || is_recent;
        match theirs.plan {
            Plan::Break { .. } => is_continued && self.is_current(theirs, settings, now),
            Plan::Pause { until: Some(until) } => until > now && (is_continued || theirs.by != self.device),
            Plan::Pause { until: None } => is_continued,
        }
    }

    fn is_current(&self, timer: &Timer, settings: &Settings, now: i64) -> bool {
        match timer.plan {
            Plan::Break { kind, at, .. } => {
                now < at + settings.ms(&kind.setting("Duration")) + LATE || self.is_break_elsewhere(now)
            }
            Plan::Pause { .. } => true,
        }
    }

    /// Compares the planner with the others and follows them if they are ahead. Returns true if so.
    /// `is_held` means that the planner waits for the screen to be unlocked.
    pub fn update(&mut self, planner: &mut Planner, settings: &Settings, now: i64, is_held: bool) -> bool {
        if is_held {
            return false;
        }
        self.notice_changes(planner, settings, now);
        let is_following = self.is_connected && self.follow(planner, settings, now);
        planner.elsewhere = self.elsewhere(now);
        is_following
    }

    fn notice_changes(&mut self, planner: &mut Planner, settings: &Settings, now: i64) {
        let left = planner.started_over.take();
        let has_started_over = left.is_some();
        if let Some(plan) = planner.plan_ahead(settings) {
            let is_new = self.mine.as_ref().is_none_or(|mine| !is_about_the_same(&mine.plan, &plan));
            if has_started_over || is_new {
                let is_put_off = planner.postpones > 0 && !has_started_over;
                let same_break = self.mine.as_ref().filter(|mine| match (&mine.plan, &plan) {
                    (Plan::Break { kind, .. }, Plan::Break { kind: other, .. }) => is_put_off && kind == other,
                    _ => false,
                });
                let break_id = same_break.map_or_else(code::new_name, |mine| mine.break_id.clone());
                // Who only waited for a break to pass keeps the name of the counter it belonged to.
                let origin = self.mine.as_ref().filter(|_| self.went_on_alone);
                let (changed, by) = origin.map_or((now, self.device.clone()), |mine| (mine.changed, mine.by.clone()));
                self.mine = Some(Timer {
                    plan,
                    break_number: planner.break_number,
                    postpones: planner.postpones,
                    break_id,
                    changed,
                    by,
                    seen: now,
                    seen_by: self.device.clone(),
                });
                self.started_over = left.map(|left| (now, left));
                self.went_on_alone &= !has_started_over;
            }
        }
        let is_in_charge = self.me.in_use && !self.is_break_elsewhere(now);
        if let Some(mine) = &mut self.mine {
            if self.me.in_use {
                mine.seen = now;
                mine.seen_by = self.device.clone();
            }
            if self.went_on_alone && is_in_charge && planner.plan_ahead(settings).is_some() {
                self.went_on_alone = false;
                mine.changed = now;
                mine.by = self.device.clone();
            }
        }
    }

    fn follow(&mut self, planner: &mut Planner, settings: &Settings, now: i64) -> bool {
        let is_away = planner.presence.is_away();
        if planner.dnd.is_on || planner.exclusions.is_blocking() || (is_away && !self.elsewhere(now).in_use) {
            return false;
        }
        let Some(theirs) = self.theirs.clone() else {
            self.started_over = None;
            return false;
        };
        let is_ahead = match (self.started_over.take(), &self.mine) {
            (Some((_, left)), _) => self.is_alive(&theirs, settings, now, left),
            // The others did not think that the user left.
            _ if is_away => self.is_current(&theirs, settings, now),
            (None, Some(mine)) => !mine.is_same(&theirs) && theirs.rank(now) > mine.rank(now),
            (None, None) => true,
        };
        if is_ahead {
            planner.follow(settings, now, &theirs.plan, theirs.break_number, theirs.postpones);
            self.went_on_alone = false;
            self.mine = Some(theirs);
        }
        is_ahead
    }

    /// What the server should know, if that is something new.
    pub fn to_publish(&self, now: i64) -> Option<Timer> {
        if !self.is_connected || self.started_over.is_some() {
            return None;
        }
        let mine = self.mine.as_ref().filter(|_| !self.went_on_alone);
        let Some(theirs) = &self.theirs else { return mine.cloned() };
        if let Some(mine) = mine {
            if !mine.is_same(theirs) && mine.rank(now) > theirs.rank(now) {
                return Some(mine.clone());
            }
        }
        let is_seen = self.me.in_use && now - theirs.seen > SEEN_EVERY;
        is_seen.then(|| Timer { seen: now, seen_by: self.device.clone(), ..theirs.clone() })
    }
}
