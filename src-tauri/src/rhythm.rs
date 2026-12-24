//! The breaks around the current one, as the break window shows them.

use crate::planner::{every, Kind};
use crate::settings::Settings;
use serde_json::{json, Value};
use std::collections::HashMap;

pub fn segments(
    settings: &Settings,
    kind: Kind,
    break_number: i64,
    starts: &HashMap<i64, i64>,
    now: i64,
) -> Vec<Value> {
    let (mini, long) = (settings.flag("miniBreak"), settings.flag("longBreak"));
    let interval = settings.ms("miniBreakInterval");
    let duration = |kind: Kind| settings.ms(&kind.setting("Duration"));
    let name = |kind| if kind == Kind::Mini { "mini" } else { "long" };
    let every = every(settings);
    let position = position(settings, break_number);

    let mut list = vec![json!({ "state": "now", "type": name(kind), "time": now })];
    let mut next = now + duration(kind);
    let mut add_next = |list: &mut Vec<Value>, kind: Kind, interval: i64| {
        next += interval;
        list.push(json!({ "state": "next", "type": name(kind), "time": next }));
        next += duration(kind);
    };

    let follows_rhythm =
        mini && long && break_number > 0 && (kind == Kind::Long) == (position == every);
    if !follows_rhythm {
        if mini != long {
            let (kind, count) = if long { (Kind::Long, every) } else { (Kind::Mini, 1) };
            add_next(&mut list, kind, interval * count);
        }
        return list;
    }
    if kind == Kind::Long {
        add_next(&mut list, Kind::Mini, interval);
    }
    for coming in position + 1..=every {
        add_next(&mut list, if coming == every { Kind::Long } else { Kind::Mini }, interval);
    }
    let past = (1..position)
        .map(|past| json!({ "state": "past", "type": "mini", "time": starts.get(&past) }));
    past.chain(list).collect()
}

/// The place of a break between two long ones, starting at 1.
pub fn position(settings: &Settings, break_number: i64) -> i64 {
    (break_number - 1) % every(settings) + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn summary(changes: Value, kind: Kind, number: i64, starts: &[(i64, i64)]) -> Vec<String> {
        let settings = Settings::for_test(changes);
        segments(&settings, kind, number, &starts.iter().copied().collect(), 1000)
            .iter()
            .map(|segment| format!("{} {} {}", segment["state"], segment["type"], segment["time"]).replace('"', ""))
            .collect()
    }

    #[test]
    fn shows_past_and_coming_breaks() {
        assert_eq!(
            summary(json!({}), Kind::Mini, 2, &[(1, 5)]),
            ["past mini 5", "now mini 1000", "next long 621000"]
        );
        assert_eq!(
            summary(json!({}), Kind::Long, 6, &[(4, 5)]),
            ["past mini null", "past mini null", "now long 1000", "next mini 901000"]
        );
    }

    #[test]
    fn shows_breaks_outside_the_rhythm() {
        assert_eq!(summary(json!({}), Kind::Long, 0, &[]), ["now long 1000"]);
        assert_eq!(
            summary(json!({ "longBreak": false }), Kind::Mini, 0, &[]),
            ["now mini 1000", "next mini 621000"]
        );
        assert_eq!(
            summary(json!({ "miniBreak": false }), Kind::Long, 0, &[]),
            ["now long 1000", "next long 2101000"]
        );
    }
}
