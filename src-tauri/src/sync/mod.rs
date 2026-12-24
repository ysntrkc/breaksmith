//! Keeps settings, breaks and statistics the same on all computers with the same code.
//!
//! The server only passes on items it cannot read, see server/README.md. An item is a setting, the
//! break counter or a few records of the statistics. It may only be replaced by who knew its latest
//! version, so nothing gets lost when two computers change it at the same time.

mod code;
mod connection;
mod group;

use crate::history::{History, Record};
use crate::settings::{self, write_atomically, Settings};
pub use connection::{Connection, Report, Target};
pub use group::Group;
use code::Keys;
use group::{Presence, Timer};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

/// Where the app finds the server, unless `syncServer` in the preferences file names another one.
const SERVER: &str = "wss://breaksmith-sync.ysntrkc.dev";

/// These belong to one computer: its monitors, files and programs, and how it was set up.
const LOCAL_SETTINGS: [&str; 19] = [
    "screen", "allScreens", "breakContentScreen", "breakInCorner", "breakCorner",
    "openAtLogin", "_migratedOpenAtLogin", "isFirstRun",
    "breakBackgroundImage", "breakImageFolder", "appExclusions", "appExclusionsCheckInterval",
    "forceX11OnWayland", "syncServer", "disableAppUpdateFeatures", "customPreferencesMessage",
    "hidePreferencesFileLocation", "hideStrictModePreferences", "useKioskMode",
];
const RECORDS_AT_ONCE: usize = 100;

fn is_synced(key: &str) -> bool {
    !LOCAL_SETTINGS.contains(&key)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Setting {
    value: Value,
    changed: i64,
    /// The version on the server. 0 if it is not there.
    seq: i64,
    /// The server does not have this value yet.
    is_new: bool,
}

/// What an item says once it is decrypted.
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Item {
    Setting { key: String, value: Value, changed: i64 },
    Timer(Timer),
    Records { records: Vec<Record> },
}

/// What has to survive a restart, in sync.json.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct State {
    code: String,
    device: String,
    /// The server knew the code at least once.
    is_known: bool,
    /// The code is being replaced by a new one.
    is_ending: bool,
    /// Another computer replaced the code.
    was_replaced: bool,
    /// Changes when the server lost everything.
    epoch: String,
    /// The latest version that arrived.
    seq: i64,
    /// Everything the server had was here at least once.
    is_complete: bool,
    settings: BTreeMap<String, Setting>,
    timer: Option<Timer>,
    timer_seq: i64,
    /// Which statistics file the numbers of records below are about.
    history: String,
    /// Records up to this one are on the server.
    records: i64,
    /// Up to this one also those of other computers go there.
    foreign_records: i64,
    /// How far the clock of the server is ahead.
    clock: i64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Status {
    Off,
    Connecting,
    On,
    Offline,
    Unknown,
    Replaced,
}

enum Sent {
    Setting { key: String, changed: i64 },
    Timer(Timer),
    Records { last: i64 },
}

/// What the app has to do after the server said something.
#[derive(Debug, Default, PartialEq)]
pub struct News {
    pub settings: Vec<(String, Value)>,
    pub has_records: bool,
}

/// Opens a connection whose reports come back to `Sync::take` with this number.
type Opener = Box<dyn Fn(u64, Target) -> Option<Connection> + Send>;

pub struct Sync {
    path: PathBuf,
    server: String,
    state: State,
    status: Status,
    keys: Option<Keys>,
    pub group: Option<Group>,
    connection: Option<Connection>,
    /// Reports of connections before this one are no longer interesting.
    session: u64,
    opener: Opener,
    /// The app asked the server for everything new and waits since then.
    asked: Option<i64>,
    is_up_to_date: bool,
    sent: HashMap<u64, Sent>,
    next_id: u64,
    has_records: bool,
    is_unsaved: bool,
    /// Texts for the server, before they go to the connection.
    outbox: Vec<String>,
}

impl Sync {
    pub fn load(path: PathBuf, settings: &Settings, opener: Opener) -> Self {
        let own = settings.text("syncServer");
        let server = if own.is_empty() { SERVER } else { own };
        let state = std::fs::read(&path).ok().and_then(|text| serde_json::from_slice::<State>(&text).ok());
        let mut sync = Self {
            path,
            server: server.into(),
            state: state.unwrap_or_default(),
            status: Status::Off,
            keys: None,
            group: None,
            connection: None,
            session: 0,
            opener,
            asked: None,
            is_up_to_date: false,
            sent: HashMap::new(),
            next_id: 0,
            has_records: true,
            is_unsaved: false,
            outbox: vec![],
        };
        if sync.state.was_replaced {
            sync.status = Status::Replaced;
        } else if !sync.state.code.is_empty() && !sync.server.is_empty() {
            sync.connect(false);
        }
        sync
    }

    pub fn is_available(&self) -> bool {
        !self.server.is_empty()
    }

    /// What other computers chose for settings that the version used here before did not know.
    /// Without this, their defaults would look like a change made on this computer.
    pub fn take_added(&self, settings: &mut Settings) {
        for key in std::mem::take(&mut settings.added) {
            if let Some(setting) = self.state.settings.get(&key).filter(|setting| is_usable(&key, &setting.value)) {
                settings.set(&key, setting.value.clone());
            }
        }
    }

    /// For the page.
    pub fn describe(&self) -> Value {
        let status = match self.status {
            Status::Off => "off",
            Status::Connecting => "connecting",
            Status::On => "on",
            Status::Offline => "offline",
            Status::Unknown => "unknown",
            Status::Replaced => "replaced",
        };
        json!({
            "available": self.is_available(),
            "status": status,
            "code": if self.is_on() { code::show(&self.state.code) } else { String::new() },
            "computers": self.group.as_ref().map_or(0, Group::connected_computers)
        })
    }

    pub fn is_on(&self) -> bool {
        !self.state.code.is_empty()
    }

    // Turning it on and off

    /// Starts with a new code.
    pub fn create(&mut self, history: &History) {
        if self.is_available() && !self.is_on() {
            self.begin(code::new_code(), history, true);
        }
    }

    /// Joins the computers with this code.
    pub fn join(&mut self, text: &str, history: &History) {
        if !self.is_available() || self.is_on() {
            return;
        }
        match code::read(text) {
            Some(code) => self.begin(code, history, false),
            None => self.status = Status::Unknown,
        }
    }

    fn begin(&mut self, code: String, history: &History, create: bool) {
        self.state = State {
            code,
            device: code::new_name(),
            is_known: create,
            history: history.device(),
            foreign_records: history.last_number(),
            ..State::default()
        };
        self.has_records = true;
        self.is_unsaved = true;
        self.connect(create);
    }

    /// Only this computer stops. The others go on, and the server keeps the data for them.
    pub fn stop(&mut self) {
        self.end(Status::Off);
    }

    fn end(&mut self, status: Status) {
        self.disconnect();
        self.keys = None;
        self.group = None;
        self.outbox.clear();
        self.state = State { was_replaced: status == Status::Replaced, ..State::default() };
        self.status = status;
        self.is_unsaved = true;
    }

    /// Makes the code useless and starts again with a new one.
    pub fn replace(&mut self) {
        if self.is_on() {
            self.state.is_ending = true;
            self.is_unsaved = true;
            self.send(json!({ "type": "replace" }));
        }
    }

    // The connection

    fn connect(&mut self, create: bool) {
        self.disconnect();
        self.status = Status::Connecting;
        let keys = Keys::new(&self.state.code);
        let target = Target {
            server: self.server.clone(),
            room: keys.room.clone(),
            password: keys.password.clone(),
            device: self.state.device.clone(),
            create,
        };
        self.keys = Some(keys);
        if self.group.is_none() {
            let timer = self.state.timer.as_ref().map(|timer| timer.shifted(-self.state.clock));
            self.group = Some(Group::new(self.state.device.clone(), timer));
        }
        self.connection = (self.opener)(self.session, target);
    }

    fn disconnect(&mut self) {
        self.session += 1;
        self.connection = None;
        self.went_offline();
    }

    fn went_offline(&mut self) {
        self.asked = None;
        self.is_up_to_date = false;
        self.sent.clear();
        self.outbox.clear();
        if let Some(group) = &mut self.group {
            group.disconnected();
        }
    }

    /// The computer was asleep.
    pub fn check(&self) {
        if let Some(connection) = &self.connection {
            connection.check();
        }
    }

    fn send(&mut self, message: Value) {
        self.outbox.push(message.to_string());
    }

    fn deliver(&mut self) {
        if let Some(connection) = &self.connection {
            self.outbox.drain(..).for_each(|text| connection.send(text));
        }
    }

    fn put(&mut self, name: &str, base: i64, item: &Item, sent: Sent) {
        let Some(keys) = &self.keys else { return };
        let key = keys.name(name);
        let data = keys.seal(&key, &serde_json::to_value(item).expect("items are JSON"));
        self.next_id += 1;
        self.sent.insert(self.next_id, sent);
        self.send(json!({ "type": "put", "id": self.next_id, "key": key, "base": base, "data": data }));
    }

    // What the server says

    pub fn take(&mut self, session: u64, report: Report, settings: &Settings, history: &History, now: i64) -> News {
        let mut news = News::default();
        if session != self.session || !self.is_on() {
            return news;
        }
        match report {
            Report::Open => {}
            Report::Text(text) => match serde_json::from_str(&text) {
                Ok(message) => self.read(&message, settings, history, now, &mut news),
                Err(error) => crate::error!("sync: the server said something strange: {error}"),
            },
            Report::Offline => {
                self.status = Status::Offline;
                self.went_offline();
            }
            // The server lost the data, for example because nobody used it for long. Bring it back.
            Report::Unknown if self.state.is_known => {
                crate::info!("sync: the server does not know the code any more, making it again");
                self.connect(true);
            }
            Report::Unknown => self.end(Status::Unknown),
            Report::Replaced if self.state.is_ending => {
                crate::info!("sync: the code was replaced, starting with a new one");
                let group = self.group.take();
                self.begin(code::new_code(), history, true);
                // The counter goes on.
                if let (Some(new), Some(old)) = (&mut self.group, group) {
                    new.mine = old.mine;
                }
            }
            Report::Replaced => {
                crate::info!("sync: the code was replaced on another computer");
                self.end(Status::Replaced);
            }
        }
        news
    }

    fn read(&mut self, message: &Value, settings: &Settings, history: &History, now: i64, news: &mut News) {
        let text = |key: &str| message[key].as_str().unwrap_or_default();
        match text("type") {
            "hello" => self.greet(text("epoch"), &message["devices"], history, now),
            "items" => {
                for item in message["items"].as_array().into_iter().flatten() {
                    self.receive(item, settings, history, news);
                }
                self.is_unsaved = true;
                let time = message["time"].as_i64();
                // Something new may arrive before the answer that has the older items.
                if self.asked.is_none() || time.is_some() {
                    let seqs = message["items"].as_array().into_iter().flatten().filter_map(|item| item["seq"].as_i64());
                    self.state.seq = seqs.fold(self.state.seq, i64::max);
                }
                if let Some((time, asked)) = time.and_then(|time| Some((time, self.asked.take()?))) {
                    self.state.clock = time - (asked + now) / 2;
                    if message["more"] == true {
                        self.pull(now);
                    } else {
                        self.is_up_to_date = true;
                        self.state.is_complete = true;
                        self.status = Status::On;
                    }
                }
                self.share_timer();
            }
            "done" => self.confirm(message["id"].as_u64(), message["seq"].as_i64().unwrap_or_default()),
            "conflict" => {
                // The item is newer than what this computer knew. Looking at it again decides what to do.
                if let Some(sent) = message["id"].as_u64().and_then(|id| self.sent.remove(&id)) {
                    if message["item"].is_null() {
                        self.forget_version(&sent);
                    } else {
                        self.receive(&message["item"], settings, history, news);
                    }
                    self.share_timer();
                }
            }
            // It stays among those that were sent, so it is not tried again before the next connection.
            "refused" => crate::warning!("sync: the server did not take an item"),
            "joined" => {
                if let Some(group) = &mut self.group {
                    group.joined(now, text("device"));
                }
            }
            "left" => {
                if let Some(group) = &mut self.group {
                    group.left(text("device"));
                }
            }
            "told" => {
                let place = "presence";
                let told = self.keys.as_ref().and_then(|keys| keys.open(place, text("data")));
                let told = told.and_then(|told| serde_json::from_value::<Presence>(told).ok());
                if let (Some(group), Some(told)) = (&mut self.group, told) {
                    let last_present = told.last_present - self.state.clock;
                    group.told(now, text("device"), Presence { last_present, ..told });
                }
            }
            _ => {}
        }
    }

    fn greet(&mut self, epoch: &str, devices: &Value, history: &History, now: i64) {
        if self.state.is_ending {
            self.send(json!({ "type": "replace" }));
            return;
        }
        if self.state.epoch != epoch {
            // Another database: whatever this computer has may be missing there.
            self.state.epoch = epoch.into();
            self.state.seq = 0;
            self.state.timer = None;
            self.state.timer_seq = 0;
            self.state.records = 0;
            self.state.foreign_records = history.last_number();
            for setting in self.state.settings.values_mut() {
                setting.seq = 0;
                setting.is_new = true;
            }
            if let Some(group) = &mut self.group {
                group.theirs = None;
            }
        }
        let file = history.device();
        if !file.is_empty() && self.state.history != file {
            // A new statistics file. The server brings back what the old one had shared.
            self.state.history = file;
            self.state.seq = 0;
            self.state.records = 0;
            self.state.foreign_records = history.last_number();
        }
        self.state.is_known = true;
        self.has_records = true;
        self.is_unsaved = true;
        if let Some(group) = &mut self.group {
            devices.as_array().into_iter().flatten().filter_map(Value::as_str).for_each(|device| group.joined(now, device));
        }
        self.pull(now);
    }

    fn pull(&mut self, now: i64) {
        self.asked = Some(now);
        self.send(json!({ "type": "pull", "since": self.state.seq }));
    }

    fn receive(&mut self, item: &Value, settings: &Settings, history: &History, news: &mut News) {
        let seq = item["seq"].as_i64().unwrap_or_default();
        let (Some(keys), Some(key), Some(data)) = (&self.keys, item["key"].as_str(), item["data"].as_str()) else {
            return;
        };
        let opened = keys.open(key, data).map(serde_json::from_value::<Item>);
        match opened {
            Some(Ok(Item::Setting { key, value, changed })) => {
                let own = self.state.settings.get(&key);
                if own.is_some_and(|own| seq <= own.seq) {
                    return;
                }
                if let Some(own) = own.filter(|own| own.is_new && own.changed > changed) {
                    // This computer has a later change. Now it knows which version that replaces.
                    let own = Setting { seq, ..own.clone() };
                    self.state.settings.insert(key, own);
                    return;
                }
                if is_usable(&key, &value) && settings.get(&key) != &value {
                    news.settings.push((key.clone(), value.clone()));
                }
                self.state.settings.insert(key, Setting { value, changed, seq, is_new: false });
            }
            Some(Ok(Item::Timer(timer))) if seq > self.state.timer_seq => {
                self.state.timer = Some(timer);
                self.state.timer_seq = seq;
            }
            Some(Ok(Item::Records { records })) => news.has_records |= history.merge(&records),
            Some(Ok(_)) => {}
            Some(Err(_)) => crate::info!("sync: an item is from a newer version of Breaksmith"),
            None => crate::warning!("sync: could not decrypt an item"),
        }
    }

    fn share_timer(&mut self) {
        let clock = self.state.clock;
        if let Some(group) = &mut self.group {
            group.is_connected = self.is_up_to_date;
            group.theirs = self.state.timer.as_ref().map(|timer| timer.shifted(-clock));
        }
    }

    fn confirm(&mut self, id: Option<u64>, seq: i64) {
        let Some(sent) = id.and_then(|id| self.sent.remove(&id)) else { return };
        match sent {
            Sent::Setting { key, changed } => {
                if let Some(setting) = self.state.settings.get_mut(&key) {
                    setting.seq = seq;
                    setting.is_new = setting.changed != changed;
                }
            }
            Sent::Timer(timer) => {
                self.state.timer = Some(timer);
                self.state.timer_seq = seq;
                self.share_timer();
            }
            Sent::Records { last } => self.state.records = last,
        }
        self.is_unsaved = true;
    }

    fn forget_version(&mut self, sent: &Sent) {
        match sent {
            Sent::Setting { key, .. } => {
                if let Some(setting) = self.state.settings.get_mut(key) {
                    setting.seq = 0;
                }
            }
            Sent::Timer(_) => {
                self.state.timer = None;
                self.state.timer_seq = 0;
            }
            Sent::Records { .. } => {}
        }
    }

    // What this computer says

    /// There are new records for the statistics.
    pub fn has_new_records(&mut self) {
        self.has_records = true;
    }

    /// Sends whatever is new on this computer. Call it often, it is quick when there is nothing.
    pub fn work(&mut self, settings: &Settings, history: &History, now: i64) {
        if self.is_on() && !self.state.is_ending {
            self.notice_settings(settings, now);
            if self.is_up_to_date {
                self.send_timer(now);
                self.send_settings();
                self.send_records(history);
            }
        }
        self.deliver();
    }

    fn notice_settings(&mut self, settings: &Settings, now: i64) {
        // Who joins takes over the settings of the others first.
        if !self.state.is_complete {
            return;
        }
        for (key, value) in settings.all().iter().filter(|(key, _)| is_synced(key) && is_usable(key, settings.get(key))) {
            let seq = match self.state.settings.get(key) {
                Some(setting) if &setting.value == value => continue,
                setting => setting.map_or(0, |setting| setting.seq),
            };
            let changed = now + self.state.clock;
            self.state.settings.insert(key.clone(), Setting { value: value.clone(), changed, seq, is_new: true });
            self.is_unsaved = true;
        }
    }

    fn send_settings(&mut self) {
        let is_waiting = |key: &str| self.sent.values().any(|sent| matches!(sent, Sent::Setting { key: sent, .. } if sent == key));
        let new: Vec<_> = self.state.settings.iter().filter(|(key, setting)| setting.is_new && !is_waiting(key))
            .map(|(key, setting)| (key.clone(), setting.clone())).collect();
        for (key, Setting { value, changed, seq, .. }) in new {
            let item = Item::Setting { key: key.clone(), value, changed };
            self.put(&format!("setting {key}"), seq, &item, Sent::Setting { key, changed });
        }
    }

    fn send_timer(&mut self, now: i64) {
        let is_waiting = self.sent.values().any(|sent| matches!(sent, Sent::Timer(_)));
        let Some(group) = &mut self.group else { return };
        let news = group.news(now);
        let timer = group.to_publish(now).filter(|_| !is_waiting);
        // The counter goes first, so nobody thinks that a break ended without knowing how.
        if let Some(timer) = timer {
            let timer = timer.shifted(self.state.clock);
            self.put("timer", self.state.timer_seq, &Item::Timer(timer.clone()), Sent::Timer(timer));
        }
        if let (Some(news), Some(keys)) = (news, &self.keys) {
            let news = Presence { last_present: news.last_present + self.state.clock, ..news };
            let data = keys.seal("presence", &serde_json::to_value(news).expect("it is JSON"));
            self.send(json!({ "type": "tell", "data": data }));
        }
    }

    fn send_records(&mut self, history: &History) {
        let is_waiting = self.sent.values().any(|sent| matches!(sent, Sent::Records { .. }));
        if !self.has_records || is_waiting {
            return;
        }
        let records = history.unsent(self.state.records, self.state.foreign_records, RECORDS_AT_ONCE);
        let Some(last) = records.last().map(|(number, _)| *number) else {
            self.has_records = false;
            return;
        };
        let records = records.into_iter().map(|(_, record)| record).collect();
        self.put(&format!("records {}", code::new_name()), 0, &Item::Records { records }, Sent::Records { last });
    }

    pub fn save(&mut self) {
        if !std::mem::take(&mut self.is_unsaved) {
            return;
        }
        let text = serde_json::to_vec(&self.state).expect("the state is JSON");
        if let Err(error) = write_atomically(&self.path, &text) {
            crate::error!("could not save what sync needs: {error}");
        }
    }
}

/// Newer versions may have settings that this one does not know, or other values for them.
fn is_usable(key: &str, value: &Value) -> bool {
    let is_same_kind = |default: &Value| std::mem::discriminant(default) == std::mem::discriminant(value);
    is_synced(key) && settings::defaults().get(key).is_some_and(is_same_kind)
}

#[cfg(test)]
mod tests;
