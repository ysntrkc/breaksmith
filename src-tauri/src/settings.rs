//! The preferences file. Its format and location are the ones the Electron version used.

use crate::paths;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::SystemTime;

const DEFAULTS: &str = include_str!("defaults.json");
const SOUND_SETTINGS: [&str; 4] =
    ["miniBreakStartSound", "miniBreakEndSound", "longBreakStartSound", "longBreakEndSound"];

pub type Store = Map<String, Value>;

pub struct Settings {
    values: Store,
    path: Option<PathBuf>,
    modified: Option<SystemTime>,
    /// Not in the file when the app started, usually because an older version wrote it.
    pub added: Vec<String>,
}

pub fn defaults() -> &'static Store {
    static STORE: OnceLock<Store> = OnceLock::new();
    STORE.get_or_init(|| {
        let mut defaults: Store = serde_json::from_str(DEFAULTS).expect("defaults.json is valid");
        if paths::is_portable() {
            defaults.insert("disableAppUpdateFeatures".into(), json!(true));
        }
        defaults
    })
}

impl Settings {
    pub fn load(path: PathBuf) -> Self {
        let mut settings = Self { values: Store::new(), path: Some(path), modified: None, added: vec![] };
        let mut saved = settings.read().unwrap_or_default();
        migrate(&mut saved);
        replace_removed_sounds(&mut saved, &paths::user_data().join("audio"));
        settings.added = defaults().keys().filter(|key| !saved.contains_key(*key)).cloned().collect();
        settings.values = defaults().clone();
        settings.values.extend(saved);
        settings.save();
        settings
    }

    #[cfg(test)]
    pub fn for_test(changes: Value) -> Self {
        let mut values = defaults().clone();
        values.extend(changes.as_object().unwrap().clone());
        Self { values, path: None, modified: None, added: vec![] }
    }

    fn read(&self) -> Option<Store> {
        let text = std::fs::read_to_string(self.path.as_ref()?).ok()?;
        match serde_json::from_str(text.trim_start_matches('\u{feff}')) {
            Ok(values) => Some(values),
            Err(error) => {
                crate::error!("could not read preferences: {error}");
                let path = self.path.as_ref()?;
                let _ = std::fs::copy(path, path.with_file_name("config.invalid.json"));
                None
            }
        }
    }

    fn file_time(&self) -> Option<SystemTime> {
        std::fs::metadata(self.path.as_ref()?).ok()?.modified().ok()
    }

    /// Takes over changes made to the file by hand. Returns true if there were any.
    pub fn refresh(&mut self) -> bool {
        let time = self.file_time();
        if time.is_none() || time == self.modified {
            return false;
        }
        self.modified = time;
        let Some(saved) = self.read() else { return false };
        let mut values = defaults().clone();
        values.extend(saved);
        let changed = values != self.values;
        self.values = values;
        changed
    }

    fn save(&mut self) {
        let Some(path) = &self.path else { return };
        let mut text = Vec::new();
        let format = serde_json::ser::PrettyFormatter::with_indent(b"\t");
        let mut serializer = serde_json::Serializer::with_formatter(&mut text, format);
        serde::Serialize::serialize(&self.values, &mut serializer).expect("preferences are JSON");
        if let Err(error) = write_atomically(path, &text) {
            crate::error!("could not save preferences: {error}");
        }
        self.modified = self.file_time();
    }

    pub fn all(&self) -> &Store {
        &self.values
    }

    pub fn get(&self, key: &str) -> &Value {
        self.values.get(key).unwrap_or(&Value::Null)
    }

    pub fn set(&mut self, key: &str, value: Value) {
        let old = self.values.insert(key.into(), value.clone());
        if old.as_ref() != Some(&value) {
            let old = old.unwrap_or(Value::Null);
            crate::info!("setting '{key}' to '{value}' (was '{old}')");
        }
        self.save();
    }

    pub fn restore_defaults(&mut self) {
        let internal = self.values.get("__internal__").cloned();
        self.values = defaults().clone();
        self.values.insert("isFirstRun".into(), json!(false));
        if let Some(internal) = internal {
            self.values.insert("__internal__".into(), internal);
        }
        self.save();
    }

    pub fn flag(&self, key: &str) -> bool {
        match self.get(key) {
            Value::Bool(value) => *value,
            _ => false,
        }
    }

    pub fn number(&self, key: &str) -> f64 {
        self.get(key).as_f64().unwrap_or_else(|| {
            defaults().get(key).and_then(Value::as_f64).unwrap_or(0.0)
        })
    }

    pub fn ms(&self, key: &str) -> i64 {
        self.number(key).round() as i64
    }

    pub fn text(&self, key: &str) -> &str {
        self.get(key).as_str().unwrap_or("")
    }

    /// The user's own text for all breaks, if they chose that. Break pages show HTML, this is plain text.
    pub fn fixed_text(&self) -> Option<String> {
        let escaped = || {
            let text = self.text("fixedText").trim().replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
            text.lines().collect::<Vec<_>>().join("<br>")
        };
        (self.flag("ideas") && self.flag("useFixedText")).then(escaped)
    }
}

pub fn write_atomically(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let temporary = path.with_extension("json.tmp");
    std::fs::write(&temporary, bytes)?;
    std::fs::rename(&temporary, path)
}

fn rename(store: &mut Store, old: &str, new: &str) {
    if let Some(value) = store.remove(old) {
        crate::info!("migrating {old} to {new} with value {value}");
        store.insert(new.into(), value);
    }
}

/// Brings preferences of older Stretchly versions, which people can import, up to date.
/// Every step only acts on names that no longer exist, so it is safe to run each time.
fn migrate(store: &mut Store) {
    rename(store, "pauseBreaksShortcut", "pauseBreaksToggleShortcut");
    rename(store, "showBreakActionsInStrictMode", "showTrayMenuInStrictMode");
    rename(store, "audio", "longBreakAudio");
    for (old, new, sound) in [
        ("microbreakStartSoundPlaying", "miniBreakStartSound", "miniBreakAudio"),
        ("breakStartSoundPlaying", "longBreakStartSound", "longBreakAudio"),
    ] {
        if let Some(playing) = store.remove(old) {
            let sound = match playing.as_bool() {
                Some(true) => store.get(sound).cloned().unwrap_or(json!("crystal-glass")),
                _ => json!("silence"),
            };
            store.insert(new.into(), sound);
        }
    }
    if let Some(time) = store.remove("timeToBreakInTray") {
        let style = if time == json!(true) { "time" } else { "default" };
        store.insert("trayIconStyle".into(), json!(style));
    }
    if let Some(inverted) = store.remove("useMonochromeInvertedTrayIcon") {
        let source = if inverted == json!(true) { "dark" } else { "system" };
        store.insert("trayIconThemeSource".into(), json!(source));
    }

    let pauses = [
        ("pauseBreaksFor30MinutesShortcut", 1_800_000),
        ("pauseBreaksFor1HourShortcut", 3_600_000),
        ("pauseBreaksFor2HoursShortcut", 7_200_000),
        ("pauseBreaksFor5HoursShortcut", 18_000_000),
    ];
    if pauses.iter().any(|(key, _)| store.contains_key(*key)) {
        let entries: Vec<Value> = pauses
            .iter()
            .map(|(key, duration)| {
                let shortcut = store.remove(*key);
                let shortcut = shortcut.as_ref().and_then(Value::as_str).unwrap_or("");
                json!({ "duration": duration, "shortcut": shortcut })
            })
            .collect();
        store.insert("pauseBreaksDurations".into(), json!(entries));
    }

    rename(store, "miniBreakAudio", "miniBreakEndSound");
    rename(store, "longBreakAudio", "longBreakEndSound");
    rename(store, "mainColor", "longBreakColor");
    for (old, new) in [("microbreak", "miniBreak"), ("break", "longBreak")] {
        for suffix in [
            "", "Duration", "Interval", "Notification", "NotificationInterval", "StrictMode",
            "Postpone", "PostponeTime", "PostponesLimit", "PostponableDurationPercent", "Ideas",
        ] {
            rename(store, &format!("{old}{suffix}"), &format!("{new}{suffix}"));
        }
    }
}

/// Older and imported Stretchly settings can name a sound the app no longer ships.
fn replace_removed_sounds(store: &mut Store, own_sounds: &Path) {
    for key in SOUND_SETTINGS {
        if store.get(key) == Some(&json!("reverie")) && !own_sounds.join("reverie.wav").exists() {
            store.insert(key.into(), json!("crystal-glass"));
        }
    }
}

pub fn find_stretchly_config() -> Option<PathBuf> {
    let mut candidates = vec![paths::app_data().join("Stretchly").join("config.json")];
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        candidates.push(
            PathBuf::from(local)
                .join("Packages/33881JanHovancik.stretchly_24fg4m0zq65je")
                .join("LocalCache/Roaming/Stretchly/config.json"),
        );
    }
    candidates.into_iter().find(|path| path.exists())
}

/// Both apps can stay installed, so Breaksmith must not inherit autostart from Stretchly.
pub fn import_stretchly(config: &Path, user_data: &Path) -> Result<(), String> {
    let text = std::fs::read_to_string(config).map_err(|error| error.to_string())?;
    let mut settings: Store = serde_json::from_str(&text).map_err(|error| error.to_string())?;
    settings.remove("disableAppUpdateFeatures");
    settings.remove("hideSyncPreferences");
    settings.remove("forceX11OnWayland");
    settings.insert("isFirstRun".into(), json!(false));
    settings.insert("openAtLogin".into(), json!(false));
    settings.insert("_migratedOpenAtLogin".into(), json!(true));
    for folder in ["images", "audio"] {
        let source = config.with_file_name(folder);
        let target = user_data.join(folder);
        let _ = std::fs::create_dir_all(&target);
        for file in std::fs::read_dir(source).into_iter().flatten().flatten() {
            let _ = std::fs::copy(file.path(), target.join(file.file_name()));
        }
    }
    let text = serde_json::to_vec_pretty(&settings).map_err(|error| error.to_string())?;
    write_atomically(&user_data.join("config.json"), &text).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn migrated(value: Value) -> Store {
        let mut store = value.as_object().unwrap().clone();
        migrate(&mut store);
        store
    }

    #[test]
    fn keeps_current_preferences_as_they_are() {
        let defaults = defaults();
        assert_eq!(&migrated(Value::Object(defaults.clone())), defaults);
    }

    #[test]
    fn renames_old_stretchly_preferences() {
        let store = migrated(json!({
            "microbreak": false, "microbreakDuration": 1, "break": true, "breakInterval": 4,
            "breakPostponableDurationPercent": 9, "mainColor": "#123456",
            "audio": "wind-chime", "breakStartSoundPlaying": true, "microbreakStartSoundPlaying": false,
            "timeToBreakInTray": true, "useMonochromeInvertedTrayIcon": false,
            "pauseBreaksFor1HourShortcut": "Ctrl+1"
        }));
        assert_eq!(Value::Object(store), json!({
            "miniBreak": false, "miniBreakDuration": 1, "longBreak": true, "longBreakInterval": 4,
            "longBreakPostponableDurationPercent": 9, "longBreakColor": "#123456",
            "longBreakEndSound": "wind-chime", "longBreakStartSound": "wind-chime",
            "miniBreakStartSound": "silence", "trayIconStyle": "time", "trayIconThemeSource": "system",
            "pauseBreaksDurations": [
                { "duration": 1800000, "shortcut": "" }, { "duration": 3600000, "shortcut": "Ctrl+1" },
                { "duration": 7200000, "shortcut": "" }, { "duration": 18000000, "shortcut": "" }
            ]
        }));
    }

    #[test]
    fn replaces_a_removed_sound_unless_the_user_has_it() {
        let folder = std::env::temp_dir().join("breaksmith-test-sounds");
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let saved = json!({ "longBreakEndSound": "reverie", "miniBreakEndSound": "tic-toc" });
        let mut store = saved.as_object().unwrap().clone();
        std::fs::write(folder.join("reverie.wav"), "").unwrap();
        replace_removed_sounds(&mut store, &folder);
        assert_eq!(store["longBreakEndSound"], "reverie");
        std::fs::remove_file(folder.join("reverie.wav")).unwrap();
        replace_removed_sounds(&mut store, &folder);
        assert_eq!(store["longBreakEndSound"], "crystal-glass");
        assert_eq!(store["miniBreakEndSound"], "tic-toc");
    }

    #[test]
    fn saves_and_picks_up_changes_made_by_hand() {
        let path = std::env::temp_dir().join("breaksmith-test-settings/config.json");
        let _ = std::fs::remove_file(&path);
        let mut settings = Settings::load(path.clone());
        settings.set("volume", json!(0.5));
        assert!(!settings.refresh());
        assert_eq!(Settings::load(path.clone()).number("volume"), 0.5);
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(&path, r#"{"volume":0.25}"#).unwrap();
        assert!(settings.refresh());
        assert_eq!(settings.number("volume"), 0.25);
        assert_eq!(settings.ms("miniBreakDuration"), 20000);
    }

    #[test]
    fn shows_the_fixed_text_as_it_was_written() {
        let text = |changes| Settings::for_test(changes).fixed_text();
        let own = " a < b & <b>c</b>\r\n\nd\n";
        assert_eq!(text(json!({ "fixedText": own })), None);
        assert_eq!(text(json!({ "fixedText": own, "useFixedText": true, "ideas": false })), None);
        let shown = "a &lt; b &amp; &lt;b&gt;c&lt;/b&gt;<br><br>d";
        assert_eq!(text(json!({ "fixedText": own, "useFixedText": true })).as_deref(), Some(shown));
    }

    #[test]
    fn imports_stretchly_preferences_without_its_autostart() {
        let folder = std::env::temp_dir().join("breaksmith-test-import");
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.join("Stretchly/audio")).unwrap();
        std::fs::write(folder.join("Stretchly/audio/own.wav"), "x").unwrap();
        let config = folder.join("Stretchly/config.json");
        std::fs::write(&config, r#"{"openAtLogin":true,"volume":0.3,"disableAppUpdateFeatures":true}"#).unwrap();
        import_stretchly(&config, &folder.join("Breaksmith")).unwrap();
        let text = std::fs::read_to_string(folder.join("Breaksmith/config.json")).unwrap();
        assert_eq!(serde_json::from_str::<Value>(&text).unwrap(), json!({
            "volume": 0.3, "isFirstRun": false, "openAtLogin": false, "_migratedOpenAtLogin": true
        }));
        assert!(folder.join("Breaksmith/audio/own.wav").exists());
    }
}
