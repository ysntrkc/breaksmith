//! The app itself. One thread owns everything and handles one message after the other; pages, the
//! menu, shortcuts and the command line only send messages.

use crate::commands::{parse_duration, Command};
use crate::history::{History, Outcome, Rest};
use crate::i18n::{Count, Texts};
use crate::icon;
use crate::images::{self, Backgrounds};
use crate::monitors::Monitors;
use crate::planner::{self, Elsewhere, Event, Kind, Planner, Step};
use crate::sensors::{self, Sensors};
use crate::settings::{self, Settings};
use crate::shuffled::Shuffled;
use crate::sync::{Connection, Report, Sync};
use crate::tray::{self, Offer, Tray};
use crate::update::{self, Found};
use crate::windows::{self, Look, Style};
use crate::{autostart, clicks, paths, platform, rhythm, shortcuts, sound, status};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_updater::Update;

/// How often to look for things that nobody tells about: the lock screen, monitors, the file.
const POLL: i64 = 2000;
const TRAY_POLL: i64 = 10_000;
const UPDATE_POLL: i64 = 48 * 3_600_000;
/// Right after login there may be no network yet.
const UPDATE_RETRY: i64 = 10 * 60_000;
const RETURNED_TIME: i64 = 15_000;
/// How long to wait for the other computers to say if the user was there instead of away.
const ABSENCE_WAIT: i64 = 60_000;

/// During a strict break nothing may close its windows or the app.
pub static IS_LOCKED: AtomicBool = AtomicBool::new(false);

pub enum Message {
    /// Something a page did.
    Page { label: String, action: String, value: Value },
    /// Something a page wants to know.
    Ask { label: String, question: String, value: Value, reply: Sender<Value> },
    Save { key: String, value: Value },
    /// The command line of a second start.
    Command(Vec<String>),
    /// A menu item or a shortcut.
    Do(String),
    Looked(Found, Option<Sender<Value>>),
    InstallFailed,
    /// The sync server said something, or the connection changed.
    Sync(u64, Report),
}

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as i64
}

struct Break {
    kind: Kind,
    id: i64,
    style: Style,
    /// One of the app's own windows was in use when the break came.
    was_active: bool,
    idea: Value,
    started: Option<i64>,
    postponable: bool,
    danger: i64,
    background: Option<String>,
    segments: Vec<Value>,
    /// The window whose appearance starts the countdown.
    main: String,
    windows: Vec<String>,
    shown: Vec<String>,
    shortcut: String,
    /// For the statistics.
    break_id: String,
    duration: i64,
    /// Known before the windows close when the time is over or the break is put off.
    outcome: Option<Outcome>,
}

impl Break {
    /// What the statistics keep of a break that ends now. Without a start nobody saw it.
    fn rest(&self, time: i64) -> Option<Rest> {
        let started = self.started?;
        let is_over = time - started >= self.duration;
        Some(Rest {
            break_id: self.break_id.clone(),
            kind: self.kind,
            outcome: self.outcome.unwrap_or(if is_over { Outcome::Completed } else { Outcome::Skipped }),
            started,
            ended: time.max(started),
            planned: self.duration,
        })
    }
}

pub struct App {
    handle: AppHandle,
    sender: Sender<Message>,
    settings: Settings,
    history: History,
    /// The break that was put off, to recognize it when it comes back.
    postponed: Option<(Kind, String)>,
    /// Time away, until it is clear that the user really was away.
    absence: Option<(i64, i64)>,
    /// Times away that wait for a connection to the other computers, and until when.
    unchecked_absences: Vec<(i64, i64, i64)>,
    sync: Sync,
    sync_status: Value,
    planner: Planner,
    sensors: Sensors,
    texts: Texts,
    locale: Value,
    mini_ideas: Shuffled<Value>,
    long_ideas: Shuffled<Value>,
    backgrounds: Backgrounds,
    tray: Option<Tray>,
    running: Option<Break>,
    next_idea: Value,
    last_break: Option<(Kind, Value)>,
    break_starts: HashMap<i64, i64>,
    danger: i64,
    was_locked: bool,
    paused_for_lock: bool,
    locked_since: i64,
    /// The break that was running when the screen was locked.
    left_break: Option<Rest>,
    displays: Value,
    presence_until: Option<i64>,
    next_poll: i64,
    next_tray: i64,
    next_update_check: i64,
    update: Option<Update>,
    is_installing: bool,
    /// The new version is still to be mentioned, at a moment when that does not disturb.
    must_offer: bool,
}

fn read_locale(app: &AppHandle, language: &str) -> Value {
    app.asset_resolver()
        .get(format!("locales/{language}.json"))
        .and_then(|asset| serde_json::from_slice(&asset.bytes).ok())
        .unwrap_or_else(|| json!({}))
}

/// The texts as the pages get them.
fn locale(app: &AppHandle, settings: &Settings) -> Value {
    let language = settings.text("language");
    json!({ "language": language, "texts": read_locale(app, language), "english": read_locale(app, "en") })
}

fn texts(locale: &Value) -> Texts {
    Texts::new(locale["language"].as_str().unwrap_or("en"), locale["texts"].clone(), locale["english"].clone())
}

impl App {
    pub fn run(handle: AppHandle, sender: Sender<Message>, receiver: Receiver<Message>) {
        let mut app = Self::new(handle, sender);
        app.start();
        loop {
            let before = now();
            let deadline = app.next_deadline().clamp(before, before + POLL);
            let message = receiver.recv_timeout(Duration::from_millis((deadline - before) as u64));
            if now() - deadline > 10_000 {
                // The computer slept. The next look at the lock screen tells if someone is back.
                app.lock(deadline);
                app.sync.check();
                app.was_locked = true;
                app.next_poll = 0;
            }
            match message {
                Ok(message) => app.handle(message),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            app.tick();
            app.share();
        }
    }

    fn new(handle: AppHandle, sender: Sender<Message>) -> Self {
        crate::info!("initializing...");
        crate::info!("loading preferences");
        let mut settings = Settings::load(paths::user_data().join("config.json"));
        let reports = sender.clone();
        let sync = Sync::load(paths::user_data().join("sync.json"), &settings, Box::new(move |session, target| {
            let reports = reports.clone();
            Some(Connection::open(target, move |report| {
                let _ = reports.send(Message::Sync(session, report));
            }))
        }));
        sync.take_added(&mut settings);
        let locale = locale(&handle, &settings);
        Self {
            history: History::load(&paths::user_data().join("statistics.db")),
            postponed: None,
            absence: None,
            unchecked_absences: vec![],
            sync,
            sync_status: Value::Null,
            planner: Planner::new(&settings, now()),
            sensors: Sensors::default(),
            texts: texts(&locale),
            locale,
            mini_ideas: Shuffled::new(vec![]),
            long_ideas: Shuffled::new(vec![]),
            backgrounds: Backgrounds::read(&settings),
            tray: None,
            running: None,
            next_idea: Value::Null,
            last_break: None,
            break_starts: HashMap::new(),
            danger: 0,
            was_locked: false,
            paused_for_lock: false,
            locked_since: 0,
            left_break: None,
            displays: Value::Null,
            presence_until: None,
            next_poll: 0,
            next_tray: 0,
            next_update_check: now() + 1000,
            update: None,
            is_installing: false,
            must_offer: false,
            settings,
            handle,
            sender,
        }
    }

    fn start(&mut self) {
        for folder in ["images", "audio"] {
            if let Err(error) = std::fs::create_dir_all(paths::user_data().join(folder)) {
                crate::error!("could not create the {folder} folder: {error}");
            }
        }
        if !self.settings.flag("_migratedOpenAtLogin") {
            self.settings.set("openAtLogin", json!(autostart::exists()));
            self.settings.set("_migratedOpenAtLogin", json!(true));
        }
        autostart::set(self.settings.flag("openAtLogin"));
        self.load_ideas();
        self.register_shortcuts();
        self.handle.set_theme(windows::theme(&self.settings));
        self.update_tray();
        if self.settings.flag("isFirstRun") {
            let monitors = Monitors::read(&self.handle);
            let window = self.look().welcome(&self.handle, &monitors);
            self.report(window);
        } else if !paths::web_view_data().exists() {
            // The first web view on a computer takes seconds, which no break should have to wait for.
            let window = self.look().warm_up(&self.handle);
            self.report(window);
        }
    }

    /// Takes over preferences that changed as a whole.
    fn restart(&mut self) {
        crate::info!("reinitializing...");
        self.planner.restart(&self.settings, now());
        self.backgrounds = Backgrounds::read(&self.settings);
        autostart::set(self.settings.flag("openAtLogin"));
        self.handle.set_theme(windows::theme(&self.settings));
        self.renew_shortcuts();
        self.change_language();
        self.emit("render-settings", self.settings.all());
        self.update_tray();
    }

    fn look(&self) -> Look<'_> {
        Look { settings: &self.settings, locale: &self.locale }
    }

    fn report<T>(&self, result: tauri::Result<T>) -> Option<T> {
        result.map_err(|error| crate::error!("could not open a window: {error}")).ok()
    }

    fn emit(&self, event: &str, value: impl serde::Serialize + Clone) {
        let _ = self.handle.emit(event, value);
    }

    fn next_deadline(&self) -> i64 {
        let deadlines = [self.planner.next_deadline(), self.presence_until, Some(self.next_poll)];
        deadlines.into_iter().flatten().min().unwrap_or(self.next_poll)
    }

    fn tick(&mut self) {
        let time = now();
        self.planner.tick(&self.settings, time, &mut self.sensors);
        self.handle_events();
        if self.presence_until.is_some_and(|until| until <= time) {
            self.close_presence();
        }
        if self.next_poll <= time {
            self.next_poll = time + POLL;
            self.poll(time);
        }
        if self.next_tray <= time {
            self.update_tray();
        }
        if self.next_update_check <= time {
            self.next_update_check = time + UPDATE_POLL;
            if self.settings.flag("checkNewVersion") && !self.settings.flag("disableAppUpdateFeatures") {
                self.look_for_update(None);
            }
        }
        self.offer_update();
    }

    /// Follows the counter of other computers or tells them about this one.
    fn share(&mut self) {
        let time = now();
        let is_in_break = self.running.as_ref().is_some_and(|running| running.started.is_some());
        let mut is_following = false;
        if let Some(group) = &mut self.sync.group {
            group.set_in_break(is_in_break);
            is_following = group.update(&mut self.planner, &self.settings, time, self.paused_for_lock);
        } else {
            self.planner.elsewhere = Elsewhere::default();
        }
        if is_following {
            crate::info!("sync: following the breaks of another computer");
            self.leave_break();
            self.handle_events();
            self.update_tray();
        }
        self.check_absences(time);
        self.sync.work(&self.settings, &self.history, time);
        let status = self.sync.describe();
        if status != self.sync_status {
            self.emit("sync-changed", &status);
            self.sync_status = status;
        }
    }

    fn take_report(&mut self, session: u64, report: Report) {
        let news = self.sync.take(session, report, &self.settings, &self.history, now());
        if news.has_records {
            self.emit("statistics-changed", ());
        }
        if !news.settings.is_empty() {
            for (key, value) in news.settings {
                self.apply_setting(&key, value);
            }
            self.emit("render-settings", self.settings.all());
            self.update_tray();
        }
    }

    fn poll(&mut self, time: i64) {
        if let Some(group) = &mut self.sync.group {
            group.look(&self.settings, time, planner::Sensors::read(&mut self.sensors));
        }
        self.sync.save();
        let is_locked = sensors::is_locked();
        if is_locked != self.was_locked {
            self.was_locked = is_locked;
            if is_locked {
                self.lock(time);
            } else {
                self.unlock();
            }
        }
        if self.settings.refresh() {
            crate::info!("preferences file changed");
            self.emit("render-settings", self.settings.all());
            self.next_tray = time;
        }
        if self.handle.get_webview_window(windows::PREFERENCES).is_some() {
            let displays = Monitors::read(&self.handle).describe();
            if displays != self.displays {
                self.emit("displays-changed", &displays);
                self.displays = displays;
            }
        }
    }

    fn handle_events(&mut self) {
        loop {
            let events = self.planner.take_events();
            if events.is_empty() {
                return;
            }
            for event in events {
                self.handle_event(event);
            }
        }
    }

    fn handle_event(&mut self, event: Event) {
        match event {
            Event::Notify(kind) => {
                if self.shows_breaks() {
                    let seconds = self.settings.ms(&kind.setting("NotificationInterval")) / 1000;
                    let key = if kind == Kind::Mini { "main.miniBreakIn" } else { "main.longBreakIn" };
                    self.notify(&self.texts.with(key, "seconds", Count::Number(seconds)));
                }
                self.planner.next_break_after_notification(&self.settings, now());
                self.update_tray();
            }
            Event::Start(kind) if !self.shows_breaks() => {
                crate::info!("{} break is on another computer", kind.name());
                self.close_presence();
                self.planner.break_started(&self.settings, now(), kind);
                self.update_tray();
            }
            Event::Start(kind) => self.start_break(kind),
            Event::Finish(kind) if self.running.is_none() => {
                if let Some(group) = &mut self.sync.group {
                    if group.is_break_elsewhere(now()) {
                        self.planner.wait_for_the_end(now(), kind);
                        return;
                    }
                    group.went_on_alone();
                }
                self.planner.next_break(&self.settings, now());
                self.update_tray();
            }
            Event::Finish(kind) => {
                if let Some(running) = &mut self.running {
                    running.outcome = Some(Outcome::Completed);
                }
                IS_LOCKED.store(false, Ordering::Relaxed);
                if self.settings.flag(&kind.setting("ManualFinish")) {
                    self.play_break_sound(kind, "EndSound");
                    let name = if kind == Kind::Mini { "miniBreak" } else { "longBreak" };
                    self.emit("enter-manual-await", name);
                    crate::info!("entering manual finish phase ({} break)", kind.name());
                } else {
                    self.change_danger(-kind.danger());
                    self.finish_break(true, true);
                }
            }
            Event::Close(_) => {
                self.close_break();
                self.update_tray();
            }
            Event::Resume => self.resume(self.shows_breaks()),
            Event::UpdateTray => self.update_tray(),
            Event::AskingStarted => {
                if !self.settings.flag("silentNotifications") {
                    sound::play(&self.handle, "wind-chime", self.settings.number("volume") / 2.0);
                }
                let duration = self.settings.ms("naturalBreaksAnswerTime");
                self.open_presence(&format!("state=asking&duration={duration}"));
            }
            Event::AskingFinished => self.close_presence(),
            Event::Returned { away } if self.is_going_on_elsewhere(now() - away) => {}
            Event::Returned { away } => {
                if self.settings.flag("naturalBreaksAsk") {
                    self.open_presence(&format!("state=returned&duration={RETURNED_TIME}&awayTime={away}"));
                    self.presence_until = Some(now() + RETURNED_TIME);
                }
                self.absence = Some((now() - away, now()));
                if self.presence_until.is_none() {
                    self.save_absence();
                }
            }
        }
    }

    fn shows_breaks(&self) -> bool {
        self.sync.group.as_ref().is_none_or(|group| group.shows_breaks(now()))
    }

    /// The user left this computer for another one with the same counter.
    fn is_going_on_elsewhere(&self, left: i64) -> bool {
        self.sync.group.as_ref().is_some_and(|group| group.is_going_on(&self.settings, now(), left))
    }

    fn handle(&mut self, message: Message) {
        match message {
            Message::Page { label, action, value } => self.handle_page(&label, &action, &value),
            Message::Ask { label, question, value, reply } => {
                if question == "latest-version" {
                    self.look_for_update(Some(reply));
                    return;
                }
                let _ = reply.send(self.answer(&label, &question, &value));
            }
            Message::Save { key, value } => self.save_setting(&key, value),
            Message::Command(arguments) => self.run_command(&arguments),
            Message::Do(action) => self.act(&action),
            Message::Looked(found, reply) => self.take_update(found, reply),
            Message::InstallFailed => {
                self.is_installing = false;
                self.open_update("failed");
                self.update_tray();
            }
            Message::Sync(session, report) => self.take_report(session, report),
        }
        self.handle_events();
    }

    fn handle_page(&mut self, label: &str, action: &str, value: &Value) {
        let source = value["source"].as_str().unwrap_or("button");
        let is_from_break = self.running.as_ref().is_some_and(|running| running.windows.iter().any(|name| name == label));
        match action {
            "loaded" if label.starts_with("break-") => self.show_break(label),
            "loaded" if label == windows::WARM_UP => windows::close(&self.handle, label),
            "loaded" => {
                let Some(window) = self.handle.get_webview_window(label) else { return };
                if label == windows::PRESENCE || label == windows::UPDATE {
                    platform::show_on_top(&window);
                } else {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
            "finish-break" if is_from_break => {
                let Some(kind) = self.running.as_ref().map(|running| running.kind) else { return };
                let is_done = value["manualAwaiting"] == true;
                let what = if is_done { "finish" } else { "skip" };
                crate::info!("{what} requested during {} break (source: {source})", kind.name());
                self.change_danger(if is_done { -kind.danger() } else { kind.danger() });
                self.finish_break(false, true);
            }
            "clickable" if is_from_break => {
                if let Some(window) = self.handle.get_webview_window(label) {
                    clicks::keep_only(&window, clicks::read(value));
                }
            }
            "postpone-break" if is_from_break => {
                crate::info!("postponement requested (source: {source})");
                self.postpone_break();
            }
            "play-sound" => {
                sound::play(&self.handle, value.as_str().unwrap_or_default(), self.settings.number("volume"));
            }
            "close-window" => windows::close(&self.handle, label),
            "was-at-desk" => {
                self.absence = None;
                self.close_presence();
                self.planner.restore_interrupted();
            }
            "open-preferences" => self.open_preferences(""),
            "restore-defaults" => self.ask_to_restore_defaults(),
            "install-update" => self.install_update(),
            "start-sync" => {
                self.sync.create(&self.history);
                self.planner.started_over = Some(0);
            }
            "join-sync" => {
                self.sync.join(value.as_str().unwrap_or_default(), &self.history);
                self.planner.started_over = Some(0);
                // The page waits for an answer, also when the code is as wrong as the last one.
                self.sync_status = Value::Null;
            }
            "stop-sync" => self.sync.stop(),
            "replace-sync-code" => self.ask_to_replace_code(),
            _ => {}
        }
    }

    fn answer(&mut self, label: &str, question: &str, value: &Value) -> Value {
        match question {
            "break" => self.break_data(label),
            "statistics" => {
                let day = |index: usize| value[index].as_i64().unwrap_or_default().clamp(-100_000, 100_000);
                self.history.between(day(0), day(1))
            }
            "sync" => self.sync.describe(),
            "displays" => {
                self.displays = Monitors::read(&self.handle).describe();
                self.displays.clone()
            }
            "local-image" => json!(images::own_image_url(value.as_str().unwrap_or_default())),
            "can-import" => json!(settings::find_stretchly_config().is_some()),
            "import" => {
                let result = settings::find_stretchly_config()
                    .ok_or_else(|| "no preferences found".to_string())
                    .and_then(|config| settings::import_stretchly(&config, &paths::user_data()));
                match result {
                    Ok(()) => {
                        crate::info!("imported Stretchly preferences, restarting");
                        self.handle.restart()
                    }
                    Err(error) => {
                        crate::error!("could not import Stretchly preferences: {error}");
                        json!(false)
                    }
                }
            }
            "debug" => {
                let data = paths::user_data();
                let step = self.planner.step().map(|step| format!("{step:?}"));
                json!({
                    "step": step,
                    "timeLeft": self.planner.time_left(now()),
                    "breakNumber": self.planner.break_number,
                    "postponesNumber": self.planner.postpones,
                    "doNotDisturb": self.planner.dnd.is_on,
                    "settingsFile": data.join("config.json"),
                    "logsFile": paths::log_file(),
                    "imagesFolder": data.join("images"),
                    "audioFolder": data.join("audio")
                })
            }
            _ => Value::Null,
        }
    }

    // Breaks

    fn start_break(&mut self, kind: Kind) {
        if let Some(running) = &self.running {
            crate::warning!("{} break already running, not starting {} break", running.kind.name(), kind.name());
            return;
        }
        crate::info!("starting {} break", kind.name());
        self.close_presence();
        let time = now();
        let given = self.next_idea.clone();
        let idea = self.pick_idea(kind);
        // The same break again shows the fixed text as it is then.
        let repeated = if self.settings.fixed_text().is_some() { given } else { idea.clone() };
        self.last_break = Some((kind, repeated));
        let limit = self.settings.ms(&kind.setting("PostponesLimit"));
        let number = self.planner.break_number;
        let position = rhythm::position(&self.settings, number);
        if position <= 1 {
            self.break_starts.clear();
        }
        let segments = rhythm::segments(&self.settings, kind, number, &self.break_starts, time);
        self.break_starts.insert(position, time);
        self.play_break_sound(kind, "StartSound");

        let is_postponed = self.planner.postpones > 0;
        let shared_id = self.sync.group.as_ref().and_then(|group| group.break_id());
        let break_id = match self.postponed.take() {
            _ if shared_id.is_some() => shared_id.unwrap_or_default(),
            Some((postponed, id)) if is_postponed && postponed == kind => id,
            _ => self.history.new_id(),
        };

        let monitors = Monitors::read(&self.handle);
        let style = Style::read(&self.settings);
        let mut chosen = monitors.chosen(&self.settings);
        let content = monitors
            .content(&self.settings)
            .filter(|content| !style.is_regular && self.settings.flag("allScreens") && chosen.contains(content));
        let main = content.or(chosen.first().copied()).unwrap_or(0);
        if style.in_corner {
            // An empty card would say nothing.
            chosen.retain(|index| content.is_none_or(|content| content == *index));
            self.make_room_in_the_corner();
        }
        let label = |index: usize| format!("break-{time}-{index}");
        self.running = Some(Break {
            kind,
            id: time,
            style,
            was_active: platform::is_active(&self.handle),
            idea,
            started: None,
            postponable: self.settings.flag(&kind.setting("Postpone")) && self.planner.postpones < limit,
            danger: self.danger,
            background: self.backgrounds.next(),
            segments,
            main: label(main),
            windows: chosen.iter().map(|index| label(*index)).collect(),
            shown: vec![],
            shortcut: String::new(),
            break_id,
            duration: self.settings.ms(&kind.setting("Duration")),
            outcome: None,
        });
        IS_LOCKED.store(self.settings.flag(&kind.setting("StrictMode")), Ordering::Relaxed);

        let page = if kind == Kind::Mini { "miniBreak.html" } else { "longBreak.html" };
        let color = self.settings.text(&kind.setting("Color")).to_string();
        let mut opened = 0;
        for index in chosen {
            let Some(monitor) = monitors.get(index) else { continue };
            let rest = windows::Rest {
                label: &label(index),
                page,
                color: &color,
                style,
                is_blank: content.is_some_and(|content| content != index),
            };
            let window = self.look().rest(&self.handle, rest, monitor);
            opened += self.report(window).is_some() as usize;
        }
        crate::info!("opened {opened} of {} monitors for the break", monitors.len());
        if opened == 0 {
            self.finish_break(false, true);
        }
        self.update_tray();
    }

    /// The app below a break in a corner was in use until the click on a button.
    fn took_focus_with_click(&self) -> bool {
        let could_take = self.running.as_ref().is_some_and(|running| running.style.in_corner && !running.was_active);
        could_take && platform::is_active(&self.handle)
    }

    /// The question about an update would lie below the break. It comes back after it.
    fn make_room_in_the_corner(&mut self) {
        if !self.is_installing && self.handle.get_webview_window(windows::UPDATE).is_some() {
            windows::close(&self.handle, windows::UPDATE);
            self.must_offer = true;
        }
    }

    fn pick_idea(&mut self, kind: Kind) -> Value {
        let has_ideas = self.settings.flag("ideas");
        let given = self.next_idea.take();
        let fixed = self.settings.fixed_text();
        match kind {
            Kind::Mini => {
                if given.as_str().is_some_and(|text| !text.is_empty()) {
                    return given;
                }
                let own = fixed.map(Value::from);
                let idea = own.or_else(|| if has_ideas { self.mini_ideas.next() } else { None });
                idea.unwrap_or_else(|| json!([""]))
            }
            Kind::Long => {
                let own = fixed.map(|text| json!([text, ""]));
                let idea = own.or_else(|| if has_ideas { self.long_ideas.next() } else { None });
                let idea = idea.unwrap_or_else(|| json!(["", ""]));
                let part = |index: usize| {
                    let part = given[index].as_str().filter(|text| !text.is_empty());
                    part.map_or_else(|| idea[index].clone(), |text| json!(text))
                };
                json!([part(0), part(1)])
            }
        }
    }

    /// What a break page shows. The first one to ask starts the clock.
    fn break_data(&mut self, label: &str) -> Value {
        let Some(running) = &mut self.running else { return Value::Null };
        if !running.windows.iter().any(|name| name == label) {
            return Value::Null;
        }
        let kind = running.kind;
        let is_first = running.started.is_none();
        let started = *running.started.get_or_insert_with(now);
        if is_first {
            running.shortcut = register_end_of_break(&self.handle, &self.settings, &self.sender);
        }
        let opacity = if self.settings.flag("transparentMode") { self.settings.number("opacity") } else { 1.0 };
        let color = format!(
            "{}{:02x}",
            self.settings.text(&kind.setting("Color")),
            (opacity.clamp(0.0, 1.0) * 255.0).round() as u8
        );
        json!([
            running.idea, started, self.settings.ms(&kind.setting("Duration")),
            self.settings.flag(&kind.setting("StrictMode")), running.postponable,
            self.settings.number(&kind.setting("PostponableDurationPercent")),
            color, running.danger, self.settings.flag("breakHealthMode"),
            running.background, running.segments
        ])
    }

    fn show_break(&mut self, label: &str) {
        let Some(running) = &mut self.running else { return };
        let is_known = running.windows.iter().any(|name| name == label);
        if !is_known || running.shown.iter().any(|name| name == label) {
            return;
        }
        let Some(window) = self.handle.get_webview_window(label) else { return };
        running.shown.push(label.into());
        let is_main = running.main == label;
        let is_first = running.shown.len() == 1;
        let kind = running.kind;
        crate::info!("{} break window loaded, showing it after {} ms", kind.name(), now() - running.id);
        let Style { is_full, is_regular, .. } = running.style;
        if is_regular {
            let _ = window.show();
            let _ = window.set_focus();
            if is_full {
                let _ = window.set_fullscreen(true);
            }
        } else {
            platform::show_on_top(&window);
            if is_first && is_full && self.settings.flag("useKioskMode") {
                platform::use_kiosk(&self.handle, true);
            }
        }
        if is_main {
            self.planner.break_started(&self.settings, now(), kind);
            self.update_tray();
        }
    }

    fn play_break_sound(&self, kind: Kind, which: &str) {
        if !self.settings.flag("silentNotifications") {
            let name = self.settings.text(&kind.setting(which));
            sound::play(&self.handle, name, self.settings.number("volume"));
        }
    }

    fn close_break(&mut self) {
        IS_LOCKED.store(false, Ordering::Relaxed);
        let took_focus = self.took_focus_with_click();
        let Some(running) = self.running.take() else { return };
        if let Some(rest) = running.rest(now()) {
            self.save_break(&rest);
        }
        shortcuts::unregister(&self.handle, &running.shortcut);
        for label in &running.windows {
            windows::close(&self.handle, label);
        }
        let is_kiosk = running.style.is_full && self.settings.flag("useKioskMode");
        if is_kiosk {
            platform::use_kiosk(&self.handle, false);
        }
        if is_kiosk || running.style.is_regular || took_focus {
            platform::give_back_focus(&self.handle);
        }
    }

    /// Another computer already knows how this break ended.
    fn leave_break(&mut self) {
        if let Some(running) = self.running.as_mut().filter(|running| running.outcome.is_none()) {
            running.started = None;
        }
        self.close_break();
    }

    fn save_break(&mut self, rest: &Rest) {
        self.history.add_break(rest);
        self.sync.has_new_records();
        self.emit("statistics-changed", ());
    }

    fn save_absence(&mut self) {
        if let Some((started, ended)) = self.absence.take() {
            self.unchecked_absences.push((started, ended, now() + ABSENCE_WAIT));
            self.check_absences(now());
        }
    }

    /// Who was at another computer was not away.
    fn check_absences(&mut self, time: i64) {
        if self.unchecked_absences.is_empty() {
            return;
        }
        let group = self.sync.group.as_ref();
        let is_known = group.is_none_or(|group| group.is_connected);
        let last_seen = group.map_or(0, |group| group.last_seen_elsewhere(time));
        let (ready, waiting) = std::mem::take(&mut self.unchecked_absences)
            .into_iter()
            .partition::<Vec<_>, _>(|(_, _, until)| is_known || *until <= time);
        self.unchecked_absences = waiting;
        for (started, ended, _) in ready {
            self.history.add_absence(started.max(last_seen.min(ended)), ended);
            self.sync.has_new_records();
            self.emit("statistics-changed", ());
        }
    }

    fn finish_break(&mut self, with_sound: bool, plan_next: bool) {
        let Some(kind) = self.running.as_ref().map(|running| running.kind) else { return };
        if with_sound {
            self.play_break_sound(kind, "EndSound");
        }
        self.close_break();
        crate::info!("finishing {} break", kind.name());
        if plan_next {
            self.planner.next_break(&self.settings, now());
        } else {
            self.planner.clear();
        }
        self.update_tray();
    }

    fn postpone_break(&mut self) {
        self.change_danger(1);
        if let Some(running) = &mut self.running {
            running.outcome = Some(Outcome::Postponed);
            self.postponed = Some((running.kind, running.break_id.clone()));
        }
        self.close_break();
        self.planner.postpone(&self.settings, now());
        crate::info!("postponing the break");
    }

    /// The shortcut that postpones a break or, once that is no longer possible, skips it.
    fn end_break(&mut self) {
        let Some(running) = &self.running else { return };
        let Some(started) = running.started else { return };
        let (kind, postponable) = (running.kind, running.postponable);
        crate::info!("end break shortcut pressed during {} break", kind.name());
        let passed = (now() - started) as f64 / self.settings.number(&kind.setting("Duration")) * 100.0;
        let can_postpone =
            postponable && passed <= self.settings.number(&kind.setting("PostponableDurationPercent"));
        if passed >= 100.0 {
            self.change_danger(-kind.danger());
            self.finish_break(false, true);
        } else if can_postpone {
            self.postpone_break();
        } else if !self.settings.flag(&kind.setting("StrictMode")) {
            self.change_danger(kind.danger());
            self.finish_break(false, true);
        }
    }

    /// How worn out the user is, for the pages to show in health mode.
    fn change_danger(&mut self, amount: i64) {
        if self.settings.flag("breakHealthMode") {
            self.danger = (self.danger + amount).clamp(0, 10);
            crate::info!("danger changed to {}", self.danger);
        }
    }

    fn skip_to(&mut self, kind: Kind, delay: i64) {
        if let Some(running) = &self.running {
            self.change_danger(running.kind.danger());
            self.close_break();
        }
        crate::info!("skipping to {} break in {delay}ms", kind.name());
        self.planner.skip_to(&self.settings, now(), kind, delay);
    }

    fn repeat_last_break(&mut self) {
        let Some((kind, idea)) = self.last_break.clone() else {
            crate::info!("no last break to start again");
            return;
        };
        if self.running.is_some() || self.planner.is_paused_or_blocked() {
            crate::info!("not starting last break again, a break is running or breaks are paused");
            return;
        }
        self.next_idea = idea;
        self.skip_to(kind, 0);
    }

    fn reset(&mut self) {
        self.close_break();
        self.danger = 0;
        self.planner.reset(&self.settings, now());
        crate::info!("resetting breaks");
        self.update_tray();
    }

    fn pause(&mut self, duration: Option<i64>) {
        if let Some(running) = &self.running {
            self.change_danger(running.kind.danger());
            self.finish_break(false, false);
        }
        self.planner.pause(now(), duration);
        match duration {
            Some(duration) => crate::info!("pausing breaks for {duration}ms"),
            None => crate::info!("pausing breaks"),
        }
        self.update_tray();
    }

    fn resume(&mut self, with_notice: bool) {
        self.planner.resume(&self.settings, now());
        crate::info!("resuming breaks");
        if with_notice {
            self.notify(&self.texts.t("main.resumingBreaks"));
        }
        self.update_tray();
    }

    /// The screen was locked or the computer went to sleep.
    fn lock(&mut self, since: i64) {
        crate::info!("System: suspend or lock");
        let is_waiting = self.planner.is_paused
            || self.planner.dnd.is_on
            || self.planner.presence.is_away()
            || self.planner.exclusions.is_blocking();
        if self.settings.flag("pauseForSuspendOrLock") && !is_waiting {
            self.paused_for_lock = true;
            self.locked_since = since;
            // Whether it was skipped shows when the user is back.
            self.left_break = self.running.as_ref().and_then(|running| running.rest(since));
            if let Some(running) = &mut self.running {
                running.started = None;
            }
            self.pause(None);
        }
    }

    fn unlock(&mut self) {
        crate::info!("System: resume or unlock");
        if std::mem::take(&mut self.paused_for_lock) {
            let time = now();
            let mut since = self.locked_since;
            if let Some(rest) = self.left_break.take().map(|rest| rest.after_leaving(time)) {
                since = since.max(rest.ended);
                self.save_break(&rest);
            }
            self.absence = Some((since, time));
            self.save_absence();
            self.resume(false);
            self.planner.started_over = Some(self.locked_since);
        }
    }

    // Everything around the breaks

    fn act(&mut self, action: &str) {
        let (name, detail) = action.split_once(':').unwrap_or((action, ""));
        match name {
            "mini" => self.skip_to(Kind::Mini, 0),
            "long" => self.skip_to(Kind::Long, 0),
            "next" => self.skip_to(self.planner.scheduled_kind(&self.settings), 0),
            "last" => self.repeat_last_break(),
            "reset" => self.reset(),
            "resume" => self.resume(false),
            "toggle" if self.planner.is_paused => self.resume(false),
            "toggle" => self.pause(None),
            "pause" if detail == "morning" => {
                self.pause(Some(crate::morning::until_morning(&self.settings, chrono::Local::now())));
            }
            "pause" => self.pause(detail.parse().ok()),
            "end-break" => self.end_break(),
            "restore-defaults" => self.restore_defaults(),
            "replace-sync-code" => self.sync.replace(),
            "preferences" => self.open_preferences(detail),
            "update" => self.install_update(),
            "quit" => {
                if IS_LOCKED.load(Ordering::Relaxed) {
                    crate::info!("preventing app closure (in break with strict mode)");
                } else {
                    self.close_break();
                    self.save_absence();
                    self.check_absences(i64::MAX);
                    self.sync.save();
                    self.handle.exit(0);
                }
            }
            _ => {}
        }
    }

    fn run_command(&mut self, arguments: &[String]) {
        crate::info!("arguments received from second instance: {arguments:?}");
        let Some(command) = Command::parse(arguments) else { return };
        let read_delay = |text: &Option<String>| match text {
            Some(text) => parse_duration(text),
            None => Some(0),
        };
        match command.name.as_str() {
            name @ ("mini" | "long") => {
                let Some(delay) = read_delay(&command.wait) else {
                    crate::error!("the wait time is not valid");
                    return;
                };
                let kind = if name == "mini" { Kind::Mini } else { Kind::Long };
                self.next_idea = match kind {
                    Kind::Mini => json!(command.title),
                    Kind::Long => json!([command.title, command.text]),
                };
                if !command.noskip || delay > 0 {
                    self.skip_to(kind, delay);
                }
            }
            "pause" => match command.duration.as_deref() {
                None | Some("indefinitely") => self.pause(None),
                Some("until-morning") => self.act("pause:morning"),
                Some(text) => match parse_duration(text) {
                    Some(duration) => self.pause(Some(duration)),
                    None => crate::error!("the duration is not valid"),
                },
            },
            "resume" if !self.planner.is_paused => {}
            name @ ("postpone" | "skip" | "finish") => {
                // The page knows if that is possible right now.
                match &self.running {
                    Some(running) if running.shown.contains(&running.main) => {
                        let _ = self.handle.emit_to(running.main.as_str(), &format!("request-{name}-break"), ());
                    }
                    _ => crate::info!("cannot {name} break (source: cli): no active break window"),
                }
            }
            name @ ("reset" | "last" | "resume" | "toggle" | "preferences") => self.act(name),
            _ => {}
        }
    }

    fn save_setting(&mut self, key: &str, value: Value) {
        self.apply_setting(key, value.clone());
        match key {
            "longBreakEndSound" => self.settings.set("miniBreakEndSound", value),
            "longBreakColor" => self.settings.set("miniBreakColor", value),
            _ => {}
        }
        self.emit("settings", self.settings.all());
        self.update_tray();
    }

    fn apply_setting(&mut self, key: &str, value: Value) {
        let time = now();
        self.settings.set(key, value.clone());
        match key {
            "naturalBreaks" => self.planner.use_presence(time, value == true),
            "monitorDnd" => self.planner.use_dnd(&self.settings, time, value == true),
            "language" => self.change_language(),
            "themeSource" => {
                self.handle.set_theme(windows::theme(&self.settings));
                if let Some(window) = self.handle.get_webview_window(windows::PREFERENCES) {
                    platform::color_caption(&window, windows::is_dark(&self.settings));
                }
            }
            "useIdeasFromSettings" | "miniBreakIdeas" | "longBreakIdeas" => self.load_ideas(),
            key if key.ends_with("Shortcut") || key == "pauseBreaksDurations" => {
                self.renew_shortcuts();
            }
            "openAtLogin" => autostart::set(value == true),
            "breakHealthMode" if value == false => self.danger = 0,
            _ => {}
        }
    }

    fn change_language(&mut self) {
        self.locale = locale(&self.handle, &self.settings);
        self.texts = texts(&self.locale);
        self.load_ideas();
        self.emit("translate", &self.locale);
    }

    fn load_ideas(&mut self) {
        let own = |settings: &Settings, key: &str| -> Vec<Value> {
            let ideas = settings.get(key).as_array().cloned().unwrap_or_default();
            ideas.into_iter().filter(|idea| idea["enabled"] == true).map(|idea| idea["data"].clone()).collect()
        };
        let (mini, long) = if self.settings.flag("useIdeasFromSettings") {
            crate::info!("loading custom break ideas from preferences file");
            (own(&self.settings, "miniBreakIdeas"), own(&self.settings, "longBreakIdeas"))
        } else {
            crate::info!("loading default break ideas");
            let mini = self.texts.ideas("miniBreakIdeas", "text").into_iter().map(Value::from);
            let titles = self.texts.ideas("longBreakIdeas", "title").into_iter();
            let long = titles.zip(self.texts.ideas("longBreakIdeas", "text"));
            (mini.collect(), long.map(|(title, text)| json!([title, text])).collect())
        };
        self.mini_ideas = Shuffled::new(mini);
        self.long_ideas = Shuffled::new(long);
    }

    /// The preferences for them changed. The one of a break that is on the screen goes on working.
    fn renew_shortcuts(&mut self) {
        shortcuts::unregister_all(&self.handle);
        self.register_shortcuts();
        if let Some(running) = self.running.as_mut().filter(|running| running.started.is_some()) {
            running.shortcut = register_end_of_break(&self.handle, &self.settings, &self.sender);
        }
    }

    fn register_shortcuts(&self) {
        let named = [
            ("pauseBreaksUntilMorningShortcut", "pause:morning"),
            ("pauseBreaksToggleShortcut", "toggle"),
            ("skipToNextScheduledBreakShortcut", "next"),
            ("skipToNextMiniBreakShortcut", "mini"),
            ("skipToNextLongBreakShortcut", "long"),
            ("resetBreaksShortcut", "reset"),
            ("startLastBreakAgainShortcut", "last"),
        ];
        let named = named.map(|(name, action)| (name, self.settings.text(name).to_string(), action.to_string()));
        let pauses = tray::pause_durations(&self.settings).into_iter().map(|(duration, shortcut)| {
            ("pauseBreaksDurations", shortcut, format!("pause:{duration}"))
        });
        for (name, shortcut, action) in named.into_iter().chain(pauses) {
            let sender = self.sender.clone();
            shortcuts::register(&self.handle, name, &shortcut, move || {
                let _ = sender.send(Message::Do(action.clone()));
            });
        }
    }

    fn update_tray(&mut self) {
        let time = now();
        self.next_tray = time + TRAY_POLL;
        if !self.settings.flag("showTrayIcon") {
            self.tray = None;
            return;
        }
        if self.tray.is_none() {
            let sender = self.sender.clone();
            let tray = Tray::new(&self.handle, move || {
                let _ = sender.send(Message::Do("preferences".into()));
            });
            self.tray = tray.map_err(|error| crate::error!("could not show the tray icon: {error}")).ok();
        }
        let Some(tray) = &mut self.tray else { return };

        let is_dark = match self.settings.text("trayIconThemeSource") {
            "light" => false,
            "dark" => true,
            _ => sensors::is_taskbar_dark(windows::is_dark(&self.settings)),
        };
        let look = icon::Look {
            paused: self.planner.is_stopped(),
            in_break: matches!(self.planner.step(), Some(Step::Finish(_))),
            monochrome: self.settings.flag("useMonochromeTrayIcon"),
            dark: is_dark,
            style: self.settings.text("trayIconStyle"),
            minutes: self
                .planner
                .time_to_next_break(&self.settings, time)
                .map(|left| (left as f64 / 60_000.0).round() as i64),
            progress: self.planner.progress(&self.settings, time),
        };
        let offer = match &self.update {
            _ if self.settings.flag("disableAppUpdateFeatures") => Offer::None,
            None => Offer::None,
            Some(_) if self.is_installing => Offer::Installing,
            Some(_) if paths::is_portable() => Offer::Download,
            Some(_) => Offer::Install,
        };
        let message = status::message(&self.planner, &self.settings, &self.texts, time);
        let items = tray::menu(&self.settings, &self.planner, &self.texts, offer, &message);
        let mut tooltip = self.texts.t("main.toolTipHeader");
        if !message.is_empty() {
            tooltip += &format!("\n\n{message}");
        }
        if let Err(error) = tray.show(&self.handle, look, offer != Offer::None, items, tooltip) {
            crate::error!("could not change the tray icon: {error}");
        }
    }

    fn notify(&self, text: &str) {
        let is_silent = self.settings.flag("silentNotifications");
        crate::info!("showing notification \"{text}\" (silent: {is_silent})");
        let mut notification = self.handle.notification().builder();
        // Windows and the Mac show the name of the app by themselves.
        notification = if cfg!(target_os = "linux") {
            notification.title("Breaksmith").body(text)
        } else {
            notification.title(text)
        };
        if !is_silent && cfg!(windows) {
            notification = notification.sound("Default");
        } else if !is_silent && cfg!(target_os = "macos") {
            notification = notification.sound("NSUserNotificationDefaultSoundName");
        }
        if let Err(error) = notification.show() {
            crate::warning!("could not show a notification: {error}");
        }
    }

    fn open_preferences(&mut self, section: &str) {
        // The focus belongs here now, also when the break ends.
        if let Some(running) = &mut self.running {
            running.was_active = true;
        }
        if let Some(window) = self.handle.get_webview_window(windows::PREFERENCES) {
            if !section.is_empty() {
                self.emit("show-section", section);
            }
            let _ = window.unminimize();
            let _ = window.show();
            let _ = window.set_focus();
            return;
        }
        let monitors = Monitors::read(&self.handle);
        self.displays = monitors.describe();
        let window = self.look().preferences(&self.handle, &monitors, section);
        self.report(window);
    }

    fn open_presence(&mut self, query: &str) {
        self.save_absence();
        self.presence_until = None;
        let monitors = Monitors::read(&self.handle);
        let page = format!("presence.html?{query}");
        let window = self.look().corner(&self.handle, &monitors, windows::PRESENCE, &page);
        self.report(window);
    }

    fn close_presence(&mut self) {
        self.save_absence();
        self.presence_until = None;
        windows::close(&self.handle, windows::PRESENCE);
    }

    fn ask_to_restore_defaults(&self) {
        self.ask_before("restore-defaults", "main.restoreDefaults", "main.warning");
    }

    fn ask_to_replace_code(&self) {
        self.ask_before("replace-sync-code", "sync.replace", "sync.replaceInfo");
    }

    fn ask_before(&self, action: &'static str, title: &str, warning: &str) {
        let sender = self.sender.clone();
        let t = |key: &str| self.texts.t(key);
        self.handle
            .dialog()
            .message(t(warning))
            .title(t(title))
            .kind(MessageDialogKind::Warning)
            .buttons(MessageDialogButtons::OkCancelCustom(t("main.continue"), t("main.cancel")))
            .show(move |is_sure| {
                if is_sure {
                    let _ = sender.send(Message::Do(action.into()));
                }
            });
    }

    fn restore_defaults(&mut self) {
        crate::info!("restoring default settings");
        self.settings.restore_defaults();
        self.restart();
    }

    // Updates

    fn look_for_update(&self, reply: Option<Sender<Value>>) {
        let sender = self.sender.clone();
        update::look(&self.handle, move |found| {
            let _ = sender.send(Message::Looked(found, reply));
        });
    }

    fn take_update(&mut self, found: Found, reply: Option<Sender<Value>>) {
        let answer = match &found {
            Found::New(update) => json!({ "version": update.version, "isNew": true }),
            Found::Nothing => json!({ "version": env!("CARGO_PKG_VERSION"), "isNew": false }),
            Found::Unknown => Value::Null,
        };
        match found {
            Found::New(update) => {
                // Who looks at the About page sees it there.
                self.must_offer |= reply.is_none() && self.settings.flag("notifyNewVersion");
                self.update = Some(*update);
            }
            Found::Nothing => self.update = None,
            Found::Unknown => self.next_update_check = self.next_update_check.min(now() + UPDATE_RETRY),
        }
        if let Some(reply) = reply {
            let _ = reply.send(answer);
        }
        self.update_tray();
    }

    /// Waits until the user is there and neither in a break nor busy.
    fn offer_update(&mut self) {
        let is_busy = self.running.is_some()
            || self.planner.is_stopped()
            || self.handle.get_webview_window(windows::PRESENCE).is_some()
            || self.handle.get_webview_window(windows::WELCOME).is_some();
        if self.must_offer && !is_busy {
            self.must_offer = false;
            self.open_update("available");
        }
    }

    fn open_update(&mut self, state: &str) {
        let Some(update) = &self.update else { return };
        let state = if paths::is_portable() && state == "available" { "download" } else { state };
        let page = format!("update.html?state={state}&version={}", update.version);
        let monitors = Monitors::read(&self.handle);
        let window = self.look().corner(&self.handle, &monitors, windows::UPDATE, &page);
        self.report(window);
    }

    fn install_update(&mut self) {
        let Some(update) = self.update.clone().filter(|_| !self.is_installing) else { return };
        if paths::is_portable() {
            let _ = tauri_plugin_opener::open_url(update::RELEASES, None::<&str>);
            windows::close(&self.handle, windows::UPDATE);
            return;
        }
        self.is_installing = true;
        self.open_update("installing");
        self.update_tray();
        let sender = self.sender.clone();
        update::install(&self.handle, update, move || {
            let _ = sender.send(Message::InstallFailed);
        });
    }
}

fn register_end_of_break(app: &AppHandle, settings: &Settings, sender: &Sender<Message>) -> String {
    let shortcut = settings.text("endBreakShortcut").to_string();
    let sender = sender.clone();
    shortcuts::register(app, "endBreakShortcut", &shortcut, move || {
        let _ = sender.send(Message::Do("end-break".into()));
    });
    shortcut
}
