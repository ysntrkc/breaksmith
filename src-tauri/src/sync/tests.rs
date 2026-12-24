//! Several computers and a server, with time and hands that the tests move.

use super::*;
use crate::history::{Outcome, Rest};
use crate::planner::{Event, Kind, Planner, Reading, Sensors, Step};
use std::sync::{Arc, Mutex};

const SECOND: i64 = 1000;
const MINUTE: i64 = 60 * SECOND;
const START: i64 = 20_000 * 24 * 60 * MINUTE;

/// Behaves like server/src/index.js.
#[derive(Default)]
struct Server {
    rooms: HashMap<String, Room>,
    epochs: usize,
}

#[derive(Default)]
struct Room {
    epoch: String,
    was_replaced: bool,
    items: Vec<(i64, String, String)>,
    devices: Vec<String>,
}

struct Desk {
    reading: Reading,
    is_dnd: bool,
}

impl Sensors for Desk {
    fn read(&mut self) -> Reading {
        self.reading
    }
    fn do_not_disturb(&mut self) -> bool {
        self.is_dnd
    }
    fn running(&mut self, _: &[String]) -> Option<String> {
        None
    }
}

/// Does what the app does, without windows.
struct Computer {
    settings: Settings,
    history: History,
    planner: Planner,
    sync: Sync,
    desk: Desk,
    /// How far this clock is ahead.
    clock: i64,
    is_used: bool,
    is_on: bool,
    has_network: bool,
    /// Where it is connected to, and as whom.
    line: Option<(String, String)>,
    target: Arc<Mutex<Option<(u64, Target)>>>,
    breaks: Vec<(Kind, i64)>,
    running: Option<(Kind, i64, String)>,
    paused_for_lock: Option<i64>,
    locked: bool,
    absences: usize,
}

impl Computer {
    fn new(name: &str, changes: Value, time: i64) -> Self {
        let mut all = json!({ "syncServer": "test", "monitorDnd": false, "miniBreakNotification": false, "longBreakNotification": false });
        all.as_object_mut().unwrap().extend(changes.as_object().unwrap().clone());
        let settings = Settings::for_test(all);
        let folder = std::env::temp_dir().join(format!("breaksmith-sync-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let target = Arc::new(Mutex::new(None));
        let opened = target.clone();
        let sync = Sync::load(folder.join("sync.json"), &settings, Box::new(move |session, target| {
            *opened.lock().unwrap() = Some((session, target));
            None
        }));
        Self {
            planner: Planner::new(&settings, time),
            history: History::load(&folder.join("statistics.db")),
            settings,
            sync,
            desk: Desk { reading: Reading::default(), is_dnd: false },
            clock: 0,
            is_used: false,
            is_on: true,
            has_network: true,
            line: None,
            target,
            breaks: vec![],
            running: None,
            paused_for_lock: None,
            locked: false,
            absences: 0,
        }
    }

    fn next_break(&self) -> Option<i64> {
        self.planner.time_to_next_break(&self.settings, 0).map(|at| at - self.clock)
    }

    fn end_break(&mut self, outcome: Outcome, now: i64) {
        let Some((kind, started, break_id)) = self.running.take() else { return };
        self.history.add_break(&Rest { break_id, kind, outcome, started, ended: now, planned: 20 * SECOND });
        self.sync.has_new_records();
    }

    fn act(&mut self, now: i64) {
        for event in self.planner.take_events() {
            match event {
                Event::Start(kind) => {
                    let group = self.sync.group.as_ref();
                    if group.is_none_or(|group| group.shows_breaks(now)) {
                        let id = group.and_then(|group| group.break_id()).unwrap_or_else(|| self.history.new_id());
                        self.breaks.push((kind, now - self.clock));
                        self.running = Some((kind, now, id));
                    }
                    self.planner.break_started(&self.settings, now, kind);
                }
                Event::Finish(kind) if self.running.is_none() => {
                    if let Some(group) = &mut self.sync.group {
                        if group.is_break_elsewhere(now) {
                            self.planner.wait_for_the_end(now, kind);
                            continue;
                        }
                        group.went_on_alone();
                    }
                    self.planner.next_break(&self.settings, now);
                }
                Event::Finish(_) => {
                    self.end_break(Outcome::Completed, now);
                    self.planner.next_break(&self.settings, now);
                }
                Event::Resume => self.planner.resume(&self.settings, now),
                Event::Returned { away } => {
                    let group = self.sync.group.as_ref();
                    if !group.is_some_and(|group| group.is_going_on(&self.settings, now, now - away)) {
                        self.absences += 1;
                    }
                }
                _ => {}
            }
        }
    }

    fn live(&mut self, time: i64, step: i64) {
        let now = time + self.clock;
        self.desk.reading.idle = if self.is_used { 0 } else { self.desk.reading.idle + step };
        self.desk.reading.locked = self.locked;
        match (self.locked, self.paused_for_lock) {
            (true, None) => {
                self.running = None;
                self.planner.pause(now, None);
                self.paused_for_lock = Some(now);
            }
            (false, Some(since)) => {
                self.paused_for_lock = None;
                self.planner.resume(&self.settings, now);
                self.planner.started_over = Some(since);
            }
            _ => {}
        }
        self.planner.tick(&self.settings, now, &mut self.desk);
        self.act(now);
        if let Some(group) = &mut self.sync.group {
            group.look(&self.settings, now, self.desk.reading);
            group.set_in_break(self.running.is_some());
            if group.update(&mut self.planner, &self.settings, now, self.paused_for_lock.is_some()) {
                self.running = None;
                self.act(now);
            }
        } else {
            self.planner.elsewhere = Default::default();
        }
        self.sync.work(&self.settings, &self.history, now);
    }

    fn hear(&mut self, report: Report, time: i64) {
        let session = self.sync.session;
        let news = self.sync.take(session, report, &self.settings, &self.history, time + self.clock);
        for (key, value) in news.settings {
            self.settings.set(&key, value);
        }
    }

    fn shown(&self) -> Vec<Value> {
        self.history.between(0, 30_000)["records"].as_array().unwrap().clone()
    }

    fn status(&self) -> String {
        self.sync.describe()["status"].as_str().unwrap().into()
    }
}

struct World {
    server: Server,
    computers: Vec<Computer>,
    time: i64,
}

impl World {
    fn new(changes: Value, count: usize) -> Self {
        static NUMBER: Mutex<usize> = Mutex::new(0);
        let mut number = NUMBER.lock().unwrap();
        *number += 1;
        let computers =
            (0..count).map(|index| Computer::new(&format!("{number}-{index}"), changes.clone(), START)).collect();
        Self { server: Server::default(), computers, time: START }
    }

    /// Computers that share a code. The first one is in use.
    fn joined(changes: Value, count: usize) -> Self {
        let mut world = Self::new(changes, count);
        world.computers[0].is_used = true;
        let first = &mut world.computers[0];
        first.sync.create(&first.history);
        world.pass(5 * SECOND);
        for index in 1..count {
            world.join(index);
        }
        world.pass(10 * SECOND);
        world
    }

    fn code(&self) -> String {
        self.computers[0].sync.describe()["code"].as_str().unwrap().into()
    }

    fn join(&mut self, index: usize) {
        let code = self.code();
        let computer = &mut self.computers[index];
        computer.sync.join(&code, &computer.history);
        computer.planner.started_over = Some(0);
    }

    fn pass(&mut self, time: i64) {
        const STEP: i64 = 500;
        let end = self.time + time;
        while self.time < end {
            self.time += STEP;
            for index in 0..self.computers.len() {
                if self.computers[index].is_on {
                    self.connect(index);
                    self.computers[index].live(self.time, STEP);
                    self.deliver(index);
                }
            }
        }
    }

    fn connect(&mut self, index: usize) {
        let computer = &mut self.computers[index];
        if !computer.has_network {
            return self.hang_up(index);
        }
        let (session, name, device, create) = match &*computer.target.lock().unwrap() {
            Some((session, target)) => (*session, target.room.clone(), target.device.clone(), target.create),
            None => return,
        };
        if computer.sync.session != session || !computer.sync.is_on() || computer.line.is_some() {
            return;
        }
        if create && !self.server.rooms.contains_key(&name) {
            self.server.epochs += 1;
            let epoch = self.server.epochs.to_string();
            self.server.rooms.insert(name.clone(), Room { epoch, ..Room::default() });
        }
        let room = self.server.rooms.get_mut(&name);
        let answer = match &room {
            None => Some(Report::Unknown),
            Some(room) if room.was_replaced => Some(Report::Replaced),
            Some(_) => None,
        };
        let others = room.map(|room| std::mem::replace(&mut room.devices, vec![])).unwrap_or_default();
        let time = self.time;
        if let Some(report) = answer {
            self.computers[index].hear(report, time);
            return;
        }
        let room = self.server.rooms.get_mut(&name).unwrap();
        room.devices = [others.clone(), vec![device.clone()]].concat();
        let hello = json!({ "type": "hello", "epoch": room.epoch, "devices": others });
        self.computers[index].line = Some((name.clone(), device.clone()));
        self.computers[index].hear(Report::Open, time);
        self.computers[index].hear(Report::Text(hello.to_string()), time);
        self.tell_others(&name, &device, json!({ "type": "joined", "device": device }));
    }

    fn hang_up(&mut self, index: usize) {
        let Some((name, device)) = self.computers[index].line.take() else { return };
        self.server.rooms.get_mut(&name).unwrap().devices.retain(|other| *other != device);
        self.computers[index].hear(Report::Offline, self.time);
        self.tell_others(&name, &device, json!({ "type": "left", "device": device }));
    }

    fn turn_off(&mut self, index: usize) {
        self.hang_up(index);
        self.computers[index].is_on = false;
    }

    fn tell_others(&mut self, room: &str, device: &str, message: Value) {
        for computer in &mut self.computers {
            if computer.line.as_ref().is_some_and(|(name, other)| name == room && other != device) {
                computer.hear(Report::Text(message.to_string()), self.time);
            }
        }
    }

    fn deliver(&mut self, index: usize) {
        let sent = std::mem::take(&mut self.computers[index].sync.outbox);
        let Some((name, device)) = self.computers[index].line.clone() else { return };
        if !self.computers[index].sync.is_on() || self.computers[index].sync.state.device != device {
            self.computers[index].line = None;
            self.server.rooms.get_mut(&name).unwrap().devices.retain(|other| *other != device);
            return self.tell_others(&name, &device, json!({ "type": "left", "device": device }));
        }
        for text in sent {
            let message: Value = serde_json::from_str(&text).unwrap();
            let room = self.server.rooms.get_mut(&name).unwrap();
            let show = |(seq, key, data): &(i64, String, String)| json!({ "seq": seq, "key": key, "data": data });
            let answer = match message["type"].as_str().unwrap() {
                "pull" => {
                    let since = message["since"].as_i64().unwrap();
                    let items: Vec<_> = room.items.iter().filter(|(seq, ..)| *seq > since).take(30).map(show).collect();
                    let more = items.len() == 30;
                    json!({ "type": "items", "items": items, "more": more, "time": self.time })
                }
                "put" => {
                    let key = message["key"].as_str().unwrap();
                    let current = room.items.iter().find(|(_, other, _)| other == key);
                    if current.map_or(0, |(seq, ..)| *seq) != message["base"].as_i64().unwrap() {
                        json!({ "type": "conflict", "id": message["id"], "item": current.map(show) })
                    } else {
                        let seq = room.items.last().map_or(0, |(seq, ..)| *seq) + 1;
                        room.items.retain(|(_, other, _)| other != key);
                        room.items.push((seq, key.into(), message["data"].as_str().unwrap().into()));
                        let news = json!({ "type": "items", "items": [show(room.items.last().unwrap())], "more": false });
                        self.tell_others(&name, &device, news);
                        json!({ "type": "done", "id": message["id"], "seq": seq })
                    }
                }
                "tell" => {
                    let news = json!({ "type": "told", "device": device, "data": message["data"] });
                    self.tell_others(&name, &device, news);
                    continue;
                }
                "replace" => {
                    room.was_replaced = true;
                    room.items.clear();
                    room.devices.clear();
                    for computer in &mut self.computers {
                        if computer.line.take_if(|(other, _)| *other == name).is_some() {
                            computer.hear(Report::Replaced, self.time);
                        }
                    }
                    return;
                }
                other => panic!("the server does not know {other}"),
            };
            self.computers[index].hear(Report::Text(answer.to_string()), self.time);
        }
    }

    /// The next break is at the same time on all of them.
    fn assert_together(&self) {
        let next: Vec<_> = self.computers.iter().map(|computer| computer.next_break()).collect();
        let first = next[0].expect("a break is planned");
        assert!(next.iter().all(|next| next.is_some_and(|next| (next - first).abs() <= SECOND)), "{next:?}");
    }

    /// The clocks of computers never agree exactly.
    fn assert_next(&self, index: usize, expected: Option<i64>) {
        let next = self.computers[index].next_break();
        let is_same = next.zip(expected).is_some_and(|(next, expected)| (next - expected).abs() <= SECOND);
        assert!(is_same, "{next:?} instead of {expected:?}");
    }

    fn breaks(&self, index: usize) -> usize {
        self.computers[index].breaks.len()
    }
}

#[test]
fn shares_settings_except_those_of_one_computer() {
    let mut world = World::new(json!({}), 2);
    world.computers[0].settings.set("volume", json!(0.3));
    world.computers[0].settings.set("screen", json!("secondary"));
    world.computers[0].settings.set("breakInCorner", json!(true));
    world.computers[0].settings.set("roundedBreakWindow", json!(true));
    world.computers[1].settings.set("volume", json!(0.7));
    world.computers[1].settings.set("language", json!("tr"));
    let first = &mut world.computers[0];
    first.sync.create(&first.history);
    world.pass(5 * SECOND);
    world.join(1);
    world.pass(5 * SECOND);
    let value = |world: &World, index: usize, key: &str| world.computers[index].settings.get(key).clone();
    // Who joins takes over what the others have.
    assert_eq!(value(&world, 1, "volume"), 0.3);
    assert_eq!(value(&world, 1, "language"), "en");
    assert_eq!(value(&world, 1, "screen"), "primary");
    assert_eq!(value(&world, 1, "breakInCorner"), false);
    assert_eq!(value(&world, 1, "roundedBreakWindow"), true);

    // Changes without a connection come together. The later one of the same setting stays.
    world.computers[0].has_network = false;
    world.pass(SECOND);
    assert_eq!(world.computers[0].status(), "offline");
    world.computers[0].settings.set("volume", json!(0.1));
    world.computers[0].settings.set("language", json!("de"));
    world.pass(SECOND);
    world.computers[1].settings.set("volume", json!(0.2));
    world.computers[1].settings.set("fullscreen", json!(true));
    world.pass(SECOND);
    world.computers[0].has_network = true;
    world.pass(2 * SECOND);
    for index in 0..2 {
        assert_eq!(value(&world, index, "volume"), 0.2);
        assert_eq!(value(&world, index, "language"), "de");
        assert_eq!(value(&world, index, "fullscreen"), true);
    }
    assert_eq!(world.computers[0].status(), "on");
    assert_eq!(world.computers[0].sync.describe()["computers"], 1);
}

#[test]
fn keeps_what_it_was_doing_after_a_restart() {
    let mut world = World::joined(json!({}), 2);
    world.computers[1].settings.set("volume", json!(0.4));
    world.pass(SECOND);
    let computer = &mut world.computers[1];
    computer.sync.save();
    let loaded = Sync::load(computer.sync.path.clone(), &computer.settings, Box::new(|_, _| None));
    assert_eq!(loaded.describe()["code"], computer.sync.describe()["code"]);
    assert_eq!(loaded.state.settings, computer.sync.state.settings);
    assert_eq!(loaded.state.seq, computer.sync.state.seq);
    assert!(loaded.state.settings.values().all(|setting| !setting.is_new));
}

#[test]
fn an_update_takes_over_settings_that_the_others_already_use() {
    let mut world = World::joined(json!({}), 2);
    world.computers[0].settings.set("fixedText", json!("Drink water"));
    world.pass(SECOND);
    let updated = &mut world.computers[1];
    // The older version kept the value it does not know in the state of sync only.
    updated.settings.set("fixedText", json!(""));
    updated.settings.added = vec!["fixedText".into(), "useFixedText".into()];
    updated.sync.take_added(&mut updated.settings);
    world.pass(SECOND);
    for computer in &world.computers {
        assert_eq!(computer.settings.text("fixedText"), "Drink water");
    }
}

#[test]
fn has_one_counter_and_shows_breaks_where_the_user_is() {
    let mut world = World::joined(json!({}), 3);
    world.assert_together();
    world.computers[1].desk.reading.idle = 60 * MINUTE;
    world.computers[2].desk.reading.idle = 60 * MINUTE;
    world.pass(40 * MINUTE);
    assert_eq!(world.breaks(0), 3);
    assert_eq!((world.breaks(1), world.breaks(2)), (0, 0));
    world.assert_together();

    // The user goes on at the second one. The counter does not care.
    let next = world.computers[0].next_break();
    world.computers[0].is_used = false;
    world.computers[1].is_used = true;
    world.pass(MINUTE);
    world.assert_next(1, next);
    world.pass(20 * MINUTE);
    assert_eq!(world.breaks(1), 2);
    world.assert_together();
    // Everybody has all breaks in the statistics.
    let shown: Vec<_> = world.computers.iter().map(|computer| computer.shown()).collect();
    assert_eq!(shown[0].len(), 5);
    assert!(shown.iter().all(|other| *other == shown[0]));
}

#[test]
fn ends_a_break_everywhere() {
    let mut world = World::joined(json!({}), 2);
    world.computers[1].is_used = true;
    world.pass(10 * MINUTE);
    assert!(world.computers.iter().all(|computer| computer.running.is_some()));
    let ids: Vec<_> = world.computers.iter().map(|computer| computer.running.clone().unwrap().2).collect();
    assert_eq!(ids[0], ids[1]);
    // Skipped on one.
    let now = world.time;
    let first = &mut world.computers[0];
    first.end_break(Outcome::Skipped, now);
    first.planner.next_break(&first.settings, now);
    world.pass(SECOND);
    assert!(world.computers[1].running.is_none());
    world.assert_together();
    assert_eq!(world.computers[1].planner.break_number, 2);

    // Put off on the other one.
    world.pass(10 * MINUTE);
    let now = world.time;
    let second = &mut world.computers[1];
    let id = second.running.clone().unwrap().2;
    second.end_break(Outcome::Postponed, now);
    second.planner.postpone(&second.settings, now);
    world.pass(SECOND);
    assert!(world.computers[0].running.is_none());
    assert_eq!(world.computers[0].planner.postpones, 1);
    world.assert_together();
    world.pass(2 * MINUTE);
    assert_eq!(world.computers[0].running.clone().unwrap().2, id);
    world.pass(MINUTE);
    for computer in &world.computers {
        let outcomes: Vec<_> = computer.shown().iter().map(|rest| rest["outcome"].clone()).collect();
        assert_eq!(outcomes, ["skipped", "completed"]);
    }
    // The third break is a long one on both.
    world.pass(10 * MINUTE);
    assert!(world.computers.iter().all(|computer| computer.running.as_ref().is_some_and(|rest| rest.0 == Kind::Long)));
}

#[test]
fn waits_until_the_break_on_the_other_computer_is_finished_by_hand() {
    let mut world = World::joined(json!({}), 2);
    world.computers[1].desk.reading.idle = 60 * MINUTE;
    world.pass(9 * MINUTE + 50 * SECOND);
    assert!(world.computers[0].running.is_some());
    // The first one stays in its break, as if it waited for a button.
    world.computers[0].planner.clear();
    world.pass(3 * MINUTE);
    assert!(matches!(world.computers[1].planner.step(), Some(Step::Finish(_))));
    let now = world.time;
    let first = &mut world.computers[0];
    first.end_break(Outcome::Completed, now);
    first.planner.next_break(&first.settings, now);
    world.pass(SECOND);
    world.assert_together();
    assert_eq!(world.breaks(1), 0);
}

#[test]
fn stops_only_when_nobody_is_at_any_computer() {
    let mut world = World::joined(json!({}), 2);
    world.computers[1].desk.reading.idle = 60 * MINUTE;
    world.pass(2 * MINUTE);
    world.computers[0].is_used = false;
    world.pass(5 * MINUTE + 40 * SECOND);
    assert!(world.computers.iter().all(|computer| computer.planner.is_stopped()));
    world.pass(20 * MINUTE);
    world.computers[1].is_used = true;
    world.pass(5 * SECOND);
    world.assert_together();
    assert!(world.computers[1].next_break().unwrap() > world.time + 9 * MINUTE);
    assert_eq!((world.computers[0].absences, world.computers[1].absences), (0, 1));
    assert_eq!(world.breaks(0) + world.breaks(1), 0);
}

#[test]
fn any_computer_can_answer_the_question() {
    let mut world = World::joined(json!({}), 2);
    world.pass(MINUTE);
    let next = world.computers[0].next_break();
    world.computers[0].is_used = false;
    world.pass(5 * MINUTE + 5 * SECOND);
    world.computers[1].is_used = true;
    world.pass(MINUTE);
    world.assert_next(0, next);
    world.assert_next(1, next);
}

#[test]
fn goes_on_when_the_user_locks_one_computer_and_uses_the_other() {
    let mut world = World::joined(json!({}), 2);
    world.pass(5 * MINUTE);
    let next = world.computers[1].next_break();
    world.computers[0].is_used = false;
    world.computers[0].locked = true;
    world.computers[1].is_used = true;
    world.pass(3 * MINUTE);
    world.assert_next(1, next);
    world.computers[0].locked = false;
    world.computers[0].is_used = true;
    world.pass(SECOND);
    world.assert_next(0, next);

    // Without anybody at the other one, it was a rest.
    world.computers[1].is_used = false;
    world.computers[0].locked = true;
    world.computers[0].is_used = false;
    world.pass(20 * MINUTE);
    world.computers[0].locked = false;
    world.computers[0].is_used = true;
    world.pass(SECOND);
    assert!(world.computers[0].next_break().unwrap() > world.time + 9 * MINUTE);
    world.assert_together();
}

#[test]
fn follows_from_the_start_and_after_sleeping_without_a_connection() {
    let mut world = World::joined(json!({}), 2);
    world.pass(5 * MINUTE);
    world.turn_off(1);
    world.pass(MINUTE);
    let next = world.computers[0].next_break();
    // It starts again, and it takes a moment until it is connected.
    let time = world.time;
    let second = &mut world.computers[1];
    second.is_on = true;
    second.is_used = true;
    second.has_network = false;
    second.planner = Planner::new(&second.settings, time);
    world.pass(10 * SECOND);
    assert_ne!(world.computers[1].next_break(), next);
    world.computers[1].has_network = true;
    world.pass(2 * SECOND);
    world.assert_next(0, next);
    world.assert_together();

    // The first one is turned off, and the user goes on at the second one a minute later.
    world.computers[1].is_used = false;
    world.turn_off(1);
    world.pass(30 * SECOND);
    world.turn_off(0);
    world.pass(MINUTE);
    let time = world.time;
    let second = &mut world.computers[1];
    second.is_on = true;
    second.is_used = true;
    second.planner = Planner::new(&second.settings, time);
    world.pass(2 * SECOND);
    world.assert_next(1, next);

    // The next morning everything starts over.
    world.turn_off(1);
    world.pass(12 * 60 * MINUTE);
    let time = world.time;
    let second = &mut world.computers[1];
    second.is_on = true;
    second.planner = Planner::new(&second.settings, time);
    world.pass(2 * SECOND);
    assert!(world.computers[1].next_break().unwrap() >= world.time + 9 * MINUTE);
}

#[test]
fn goes_on_alone_without_a_connection_and_comes_together_again() {
    let mut world = World::joined(json!({}), 2);
    world.computers[1].is_used = true;
    world.computers[0].has_network = false;
    world.pass(3 * MINUTE);
    // The later break counts, wherever it was.
    let now = world.time;
    let first = &mut world.computers[0];
    first.planner.skip_to(&first.settings, now, Kind::Mini, 0);
    world.pass(MINUTE);
    let next = world.computers[0].next_break();
    assert_ne!(world.computers[1].next_break(), next);
    world.computers[0].has_network = true;
    world.pass(2 * SECOND);
    world.assert_next(0, next);
    world.assert_together();
    world.pass(10 * MINUTE);
    assert_eq!(world.computers[0].shown(), world.computers[1].shown());
}

#[test]
fn pauses_and_resumes_everywhere() {
    let mut world = World::joined(json!({}), 2);
    let now = world.time;
    world.computers[0].planner.pause(now, Some(30 * MINUTE));
    world.pass(SECOND);
    assert!(world.computers[1].planner.is_paused);
    world.pass(29 * MINUTE);
    assert!(world.computers.iter().all(|computer| computer.planner.is_paused));
    world.pass(MINUTE);
    world.assert_together();

    let now = world.time;
    world.computers[0].planner.pause(now, None);
    world.pass(MINUTE);
    assert!(world.computers[1].planner.is_paused);
    let now = world.time;
    let second = &mut world.computers[1];
    second.is_used = true;
    second.planner.resume(&second.settings, now);
    world.pass(SECOND);
    assert!(!world.computers[0].planner.is_paused);
    world.assert_together();
}

#[test]
fn does_not_disturb_only_one_computer() {
    let mut world = World::joined(json!({ "monitorDnd": true }), 2);
    world.computers[0].desk.is_dnd = true;
    world.computers[1].desk.reading.idle = 60 * MINUTE;
    world.pass(25 * MINUTE);
    assert_eq!((world.breaks(0), world.breaks(1)), (0, 0));
    // Somebody comes to the second one while the first one still shows a presentation.
    world.computers[0].is_used = false;
    world.computers[1].is_used = true;
    world.pass(12 * MINUTE);
    assert!(world.breaks(1) >= 1);
    world.computers[0].desk.is_dnd = false;
    world.pass(5 * SECOND);
    world.assert_together();
}

#[test]
fn works_with_clocks_that_are_wrong() {
    let mut world = World::new(json!({}), 2);
    world.computers[1].clock = 7 * MINUTE;
    world.computers[1].planner = Planner::new(&world.computers[1].settings, START + 7 * MINUTE);
    world.computers[0].is_used = true;
    let first = &mut world.computers[0];
    first.sync.create(&first.history);
    world.pass(5 * SECOND);
    world.join(1);
    world.pass(5 * SECOND);
    world.assert_together();
    world.computers[1].is_used = true;
    world.pass(37 * MINUTE);
    world.assert_together();
    let times = |world: &World, index: usize| -> Vec<i64> { world.computers[index].breaks.iter().map(|(_, at)| *at).collect() };
    assert_eq!(times(&world, 0).len(), 3);
    assert!(times(&world, 0).iter().zip(times(&world, 1)).all(|(one, other)| (one - other).abs() <= SECOND));
}

#[test]
fn does_not_talk_when_nothing_happens() {
    let mut world = World::joined(json!({}), 2);
    world.pass(MINUTE);
    let versions = |world: &World| world.server.rooms.values().next().unwrap().items.last().unwrap().0;
    let before = versions(&world);
    world.pass(8 * MINUTE);
    // Only that somebody is still there.
    assert!(versions(&world) - before <= 5, "{}", versions(&world) - before);
    world.computers[0].is_used = false;
    world.pass(10 * MINUTE);
    let before = versions(&world);
    world.pass(60 * MINUTE);
    assert_eq!(versions(&world), before);
}

#[test]
fn gets_everything_when_something_new_arrives_in_between() {
    let mut world = World::joined(json!({}), 2);
    world.computers[1].has_network = false;
    world.pass(SECOND);
    world.computers[0].settings.set("volume", json!(0.2));
    world.pass(SECOND);
    world.computers[1].has_network = true;
    // The second one asked for what it missed, and before the answer the first one changes something.
    world.connect(1);
    world.computers[0].settings.set("language", json!("de"));
    let time = world.time;
    world.computers[0].live(time, 0);
    world.deliver(0);
    world.pass(2 * SECOND);
    assert_eq!(world.computers[1].status(), "on");
    assert_eq!(world.computers[1].settings.get("volume"), 0.2);
    assert_eq!(world.computers[1].settings.get("language"), "de");
}

#[test]
fn notices_that_the_user_left_after_sync_is_turned_off() {
    let mut world = World::joined(json!({}), 2);
    world.computers[1].is_used = true;
    world.pass(MINUTE);
    world.computers[0].sync.stop();
    world.computers[0].is_used = false;
    world.pass(8 * MINUTE);
    assert!(world.computers[0].planner.is_stopped());
    assert!(!world.computers[1].planner.is_stopped());
}

#[test]
fn shares_the_breaks_of_a_new_statistics_file() {
    let mut world = World::joined(json!({}), 2);
    world.pass(12 * MINUTE);
    world.hang_up(0);
    let folder = std::env::temp_dir().join(format!("breaksmith-sync-new-file-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    world.computers[0].history = History::load(&folder.join("statistics.db"));
    world.pass(12 * MINUTE);
    assert_eq!(world.computers[0].shown().len(), 2);
    assert_eq!(world.computers[0].shown(), world.computers[1].shown());
}

#[test]
fn refuses_wrong_codes() {
    let mut world = World::joined(json!({}), 2);
    world.computers[1].sync.stop();
    assert_eq!(world.computers[1].status(), "off");
    for code in ["1234", "0000-0000-0000-0000-0000-0000-00"] {
        let second = &mut world.computers[1];
        second.sync.join(code, &second.history);
        world.pass(2 * SECOND);
        assert_eq!(world.computers[1].status(), "unknown", "{code}");
        assert!(!world.computers[1].sync.is_on());
    }
    world.join(1);
    world.pass(2 * SECOND);
    assert_eq!(world.computers[1].status(), "on");
}

#[test]
fn replaces_the_code() {
    let mut world = World::joined(json!({}), 2);
    world.pass(12 * MINUTE);
    let (code, next) = (world.code(), world.computers[0].next_break());
    world.computers[0].sync.replace();
    world.pass(5 * SECOND);
    assert_ne!(world.code(), code);
    assert_eq!(world.computers[0].status(), "on");
    world.assert_next(0, next);
    assert_eq!(world.computers[1].status(), "replaced");
    assert!(!world.computers[1].sync.is_on());
    world.join(1);
    world.pass(5 * SECOND);
    world.assert_together();
    assert_eq!(world.computers[0].shown(), world.computers[1].shown());
    assert_eq!(world.computers[0].shown().len(), 1);
}

#[test]
fn brings_everything_back_when_the_server_lost_it() {
    let mut world = World::joined(json!({}), 2);
    world.pass(12 * MINUTE);
    world.turn_off(1);
    world.hang_up(0);
    world.server.rooms.clear();
    world.computers[0].settings.set("volume", json!(0.2));
    world.pass(5 * SECOND);
    assert_eq!(world.computers[0].status(), "on");
    let time = world.time;
    let second = &mut world.computers[1];
    second.is_on = true;
    second.planner = Planner::new(&second.settings, time);
    world.pass(5 * SECOND);
    assert_eq!(world.computers[1].settings.get("volume"), 0.2);
    world.assert_together();
    // Somebody new gets the breaks from before, too.
    let mut third = Computer::new("third", json!({}), world.time);
    third.is_used = true;
    world.computers.push(third);
    world.join(2);
    world.pass(5 * SECOND);
    assert_eq!(world.computers[2].shown(), world.computers[0].shown());
    assert_eq!(world.computers[2].shown().len(), 1);
}
