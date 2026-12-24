//! The icon in the taskbar or menu bar and its menu.

use crate::i18n::Texts;
use crate::icon::{self, Look};
use crate::planner::{Kind, Planner, Step};
use crate::settings::Settings;
use crate::shortcuts;
use tauri::image::Image;
use tauri::menu::{IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::AppHandle;

#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    Text(String),
    Separator,
    Action { id: String, text: String, shortcut: String },
    Submenu { text: String, items: Vec<Item> },
}

/// What the tray offers about a new version.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Offer {
    None,
    Install,
    Download,
    Installing,
}

fn action(id: impl Into<String>, text: String, shortcut: &str) -> Item {
    Item::Action { id: id.into(), text, shortcut: shortcut.into() }
}

pub fn menu(settings: &Settings, planner: &Planner, texts: &Texts, offer: Offer, message: &str) -> Vec<Item> {
    let t = |key: &str| texts.t(key);
    let mut items = vec![];
    let is_strict = matches!(planner.step(), Some(Step::Finish(kind)) if settings.flag(&kind.setting("StrictMode")));
    let is_locked = is_strict && !settings.flag("showTrayMenuInStrictMode");

    if offer != Offer::None && !is_strict {
        items.push(match offer {
            Offer::Installing => Item::Text(t("update.installing")),
            Offer::Download => action("update", t("main.downloadLatestVersion"), ""),
            _ => action("update", t("update.install"), ""),
        });
        items.push(Item::Separator);
    }
    if !message.is_empty() {
        items.extend(message.lines().map(|line| Item::Text(line.into())));
        items.push(Item::Separator);
    }
    if is_locked {
        return items;
    }

    if !planner.is_paused_or_blocked() {
        let mut breaks = vec![];
        for (kind, id, text) in [
            (Kind::Mini, "mini", "main.toMiniBreak"),
            (Kind::Long, "long", "main.toLongBreak"),
        ] {
            if settings.flag(&kind.setting("")) {
                let shortcut = settings.text(&format!("skipToNext{}BreakShortcut", kind.name()));
                breaks.push(action(id, t(text), shortcut));
            }
        }
        if !breaks.is_empty() {
            items.push(Item::Submenu { text: t("main.skipToTheNext"), items: breaks });
        }
    }

    let toggle = settings.text("pauseBreaksToggleShortcut");
    if planner.is_paused {
        items.push(action("resume", t("main.resume"), toggle));
    } else if !planner.is_paused_or_blocked() {
        let mut pauses: Vec<Item> = pause_durations(settings)
            .into_iter()
            .map(|(duration, shortcut)| {
                let minutes = duration / 60_000;
                let text = if minutes % 60 == 0 {
                    texts.count("utils.hours", minutes / 60)
                } else {
                    texts.count("utils.minutes", minutes)
                };
                action(format!("pause:{duration}"), text, &shortcut)
            })
            .collect();
        let morning = settings.text("pauseBreaksUntilMorningShortcut");
        pauses.push(action("pause:morning", t("main.untilMorning"), morning));
        pauses.push(Item::Separator);
        pauses.push(action("pause", t("main.indefinitely"), toggle));
        items.push(Item::Submenu { text: t("main.pause"), items: pauses });
        items.push(action("reset", t("main.resetBreaks"), settings.text("resetBreaksShortcut")));
    }
    items.extend([
        Item::Separator,
        action("preferences", t("main.preferences"), ""),
        action("preferences:advanced", t("main.advancedPreferences"), ""),
        Item::Separator,
        action("quit", t("main.quitStretchly"), ""),
    ]);
    items
}

/// The chosen pauses with their shortcuts, without the ones that make no sense.
pub fn pause_durations(settings: &Settings) -> Vec<(i64, String)> {
    let defaults = crate::settings::defaults();
    let saved = settings.get("pauseBreaksDurations").as_array();
    let entries = saved.or_else(|| defaults["pauseBreaksDurations"].as_array());
    let read = |entry: &serde_json::Value| {
        let duration = entry["duration"].as_i64()?;
        let is_valid = duration > 0 && duration <= i32::MAX as i64 && duration % 60_000 == 0;
        let shortcut = match &entry["shortcut"] {
            serde_json::Value::Null => "",
            shortcut => shortcut.as_str()?,
        };
        is_valid.then(|| (duration, shortcut.to_string()))
    };
    entries.into_iter().flatten().filter_map(read).collect()
}

fn add(app: &AppHandle, items: &[Item], append: &dyn Fn(&dyn IsMenuItem<tauri::Wry>) -> tauri::Result<()>) -> tauri::Result<()> {
    for item in items {
        match item {
            Item::Text(text) => append(&MenuItem::new(app, escaped(text), false, None::<&str>)?)?,
            Item::Separator => append(&PredefinedMenuItem::separator(app)?)?,
            Item::Action { id, text, shortcut } => {
                let shortcut = shortcuts::normalize(shortcut);
                let item = MenuItem::with_id(app, id, escaped(text), true, shortcut)
                    .or_else(|_| MenuItem::with_id(app, id, escaped(text), true, None::<&str>))?;
                append(&item)?;
            }
            Item::Submenu { text, items } => {
                let submenu = Submenu::new(app, escaped(text), true)?;
                add(app, items, &|item| submenu.append(item))?;
                append(&submenu)?;
            }
        }
    }
    Ok(())
}

/// Menus take a single & as the mark of a key.
fn escaped(text: &str) -> String {
    text.replace('&', "&&")
}

pub struct Tray {
    icon: TrayIcon,
    items: Vec<Item>,
    image: (String, bool),
    tooltip: String,
}

impl Tray {
    pub fn new(app: &AppHandle, on_double_click: impl Fn() + Send + Sync + 'static) -> tauri::Result<Self> {
        let icon = TrayIconBuilder::with_id("tray")
            .on_tray_icon_event(move |_, event| {
                if let TrayIconEvent::DoubleClick { button: MouseButton::Left, .. } = event {
                    on_double_click();
                }
            })
            .build(app)?;
        Ok(Self { icon, items: vec![], image: Default::default(), tooltip: String::new() })
    }

    /// Changes only what is different, because a menu that changes while it is open closes.
    pub fn show(
        &mut self,
        app: &AppHandle,
        look: Look,
        has_mark: bool,
        items: Vec<Item>,
        tooltip: String,
    ) -> tauri::Result<()> {
        let image = (icon::file_name(look, cfg!(target_os = "macos")), has_mark);
        if self.image != image {
            if let Some(file) = app.asset_resolver().get(format!("images/app-icons/{}", image.0)) {
                let is_template = image.0.contains("Template");
                let mut picture = Image::from_bytes(&file.bytes)?.to_owned();
                if has_mark {
                    picture = icon::mark(&picture, is_template);
                }
                if is_template {
                    self.icon.set_icon_templated(Some(picture))?;
                } else {
                    self.icon.set_icon(Some(picture))?;
                }
            }
            self.image = image;
        }
        if self.items != items {
            let menu = Menu::new(app)?;
            add(app, &items, &|item| menu.append(item))?;
            self.icon.set_menu(Some(menu))?;
            self.items = items;
        }
        if self.tooltip != tooltip {
            self.icon.set_tooltip(Some(&tooltip))?;
            self.tooltip = tooltip;
        }
        Ok(())
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        let _ = self.icon.app_handle().remove_tray_by_id("tray");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn ids(items: &[Item]) -> Vec<String> {
        items
            .iter()
            .flat_map(|item| match item {
                Item::Text(text) => vec![format!("({text})")],
                Item::Separator => vec!["-".into()],
                Item::Action { id, .. } => vec![id.clone()],
                Item::Submenu { items, .. } => ids(items),
            })
            .collect()
    }

    fn texts() -> Texts {
        let english: serde_json::Value = serde_json::from_str(include_str!("../../app/locales/en.json")).unwrap();
        Texts::new("en", english.clone(), english)
    }

    fn show(changes: serde_json::Value, offer: Offer, prepare: impl Fn(&Settings, &mut Planner)) -> String {
        let settings = Settings::for_test(changes);
        let mut planner = Planner::new(&settings, 0);
        prepare(&settings, &mut planner);
        ids(&menu(&settings, &planner, &texts(), offer, "")).join(" ")
    }

    #[test]
    fn offers_what_is_possible() {
        assert_eq!(
            show(json!({}), Offer::None, |_, _| {}),
            "mini long pause:1800000 pause:3600000 pause:7200000 pause:18000000 pause:morning - pause reset \
             - preferences preferences:advanced - quit"
        );
        assert_eq!(
            show(json!({}), Offer::Install, |_, planner| planner.pause(0, None)),
            "update - resume - preferences preferences:advanced - quit"
        );
        assert!(show(json!({}), Offer::Installing, |_, _| {}).starts_with("(Updating…)"));
    }

    #[test]
    fn has_no_way_out_of_a_strict_break() {
        let start = |settings: &Settings, planner: &mut Planner| planner.break_started(settings, 0, Kind::Mini);
        assert_eq!(show(json!({ "miniBreakStrictMode": true }), Offer::Install, start), "");
        let settings = json!({ "miniBreakStrictMode": true, "showTrayMenuInStrictMode": true });
        assert!(show(settings, Offer::Install, start).ends_with("quit"));
    }

    #[test]
    fn ignores_wrong_pause_durations() {
        let durations = |list| pause_durations(&Settings::for_test(json!({ "pauseBreaksDurations": list })));
        assert_eq!(durations(json!([{ "duration": 60000, "shortcut": "F1" }])), [(60000, "F1".to_string())]);
        assert_eq!(durations(json!([{ "duration": 5 }, { "duration": 90000 }, {}])), []);
        assert_eq!(durations(json!([])), []);
        assert_eq!(durations(json!("text")).len(), 4);
    }
}
