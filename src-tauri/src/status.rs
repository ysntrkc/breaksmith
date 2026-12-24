//! What the tray says about the next break.

use crate::i18n::Texts;
use crate::planner::{every, Kind, Planner, Step};
use crate::settings::Settings;

pub fn message(planner: &Planner, settings: &Settings, texts: &Texts, now: i64) -> String {
    let t = |key: &str| texts.t(&format!("statusMessages.{key}"));
    let step = planner.step();
    if matches!(step, Some(Step::Finish(_))) {
        return String::new();
    }
    if planner.is_paused {
        return match planner.time_left(now) {
            Some(left) => format!("{} - {} {}", t("paused"), t("resuming"), texts.in_about(left)),
            None => format!("{} {}", t("paused"), t("indefinitely")),
        };
    }
    if planner.is_stopped() && planner.dnd.is_on {
        return format!("{} - {}", t("paused"), t("dndMode"));
    }
    if planner.is_stopped() && planner.exclusions.is_blocking() {
        return format!("{} - {}", t("paused"), t("appExclusion"));
    }
    let next = || texts.in_about(planner.time_to_next_break(settings, now).unwrap_or(0));
    match step {
        Some(Step::Start(Kind::Long) | Step::Notify(Kind::Long)) => {
            format!("{} {}", t("nextLongBreak"), next())
        }
        Some(Step::Start(Kind::Mini) | Step::Notify(Kind::Mini)) => {
            let mut message = format!("{} {}", t("nextMiniBreak"), next());
            if settings.flag("longBreak") {
                let breaks = every(settings) - planner.break_number % every(settings);
                let after = texts.count("statusMessages.afterMiniBreak", breaks);
                message += &format!("\n{} {after}", t("nextLongBreak"));
            }
            message
        }
        _ => String::new(),
    }
}
