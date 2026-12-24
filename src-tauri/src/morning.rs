//! How long to pause until morning.

use crate::settings::Settings;
use chrono::{DateTime, Datelike, Duration, Local, TimeZone, Timelike};

pub fn until_morning(settings: &Settings, now: DateTime<Local>) -> i64 {
    let morning_of = |day| {
        if settings.text("morningHour") == "sunrise" {
            sunrise(day, (settings.number("posLatitude"), settings.number("posLongitude")))
        } else {
            at(day, settings.number("morningHour").clamp(0.0, 23.0) as u32)
        }
    };
    let morning = morning_of(now);
    // The same hour as the morning already counts as past, as in earlier versions.
    // From noon, a day later is the next date even when the clocks change.
    let morning = if now.hour() >= morning.hour() { morning_of(at(now, 12) + Duration::days(1)) } else { morning };
    crate::info!("got {morning} as the morning after {now}");
    (morning - now).num_milliseconds().max(60_000)
}

fn at(day: DateTime<Local>, hour: u32) -> DateTime<Local> {
    let time = day.date_naive().and_hms_opt(hour, 0, 0).expect("the hour is below 24");
    Local.from_local_datetime(&time).earliest().unwrap_or(day)
}

/// The sunrise equation; good to a few minutes. Places without a sunrise that day get 6:00.
fn sunrise(day: DateTime<Local>, (latitude, longitude): (f64, f64)) -> DateTime<Local> {
    let noon = at(day, 12);
    let days = (noon.timestamp() as f64 / 86400.0 + 2440587.5 - 2451545.0 + 0.0008).round();
    let mean_noon = days - longitude / 360.0;
    let anomaly = (357.5291 + 0.98560028 * mean_noon).rem_euclid(360.0).to_radians();
    let center = 1.9148 * anomaly.sin() + 0.02 * (2.0 * anomaly).sin() + 0.0003 * (3.0 * anomaly).sin();
    let sun = (anomaly.to_degrees() + center + 180.0 + 102.9372).rem_euclid(360.0).to_radians();
    let transit = 2451545.0 + mean_noon + 0.0053 * anomaly.sin() - 0.0069 * (2.0 * sun).sin();
    let tilt = (sun.sin() * 23.4397f64.to_radians().sin()).asin();
    let latitude = latitude.to_radians();
    let angle = ((-0.833f64).to_radians().sin() - latitude.sin() * tilt.sin()) / (latitude.cos() * tilt.cos());
    if !(-1.0..=1.0).contains(&angle) {
        return at(day, 6);
    }
    let rise = transit - angle.acos().to_degrees() / 360.0;
    let rise = Local.timestamp_opt(((rise - 2440587.5) * 86400.0) as i64, 0).earliest().unwrap_or(noon);
    // The equation can land on the day before or after where the clock is far from the sun.
    let shift = day.num_days_from_ce() - rise.num_days_from_ce();
    rise + Duration::days(shift as i64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn hours(changes: serde_json::Value, hour: u32) -> f64 {
        let now = Local.with_ymd_and_hms(2026, 1, 15, hour, 0, 0).unwrap();
        until_morning(&Settings::for_test(changes), now) as f64 / 3_600_000.0
    }

    #[test]
    fn waits_for_the_next_morning_hour() {
        assert_eq!(hours(json!({}), 23), 7.0);
        assert_eq!(hours(json!({}), 2), 4.0);
        assert_eq!(hours(json!({ "morningHour": 8 }), 8), 24.0);
    }

    #[test]
    fn keeps_the_hour_when_the_clocks_change() {
        // Only says something where the clocks change; try it with TZ=America/New_York.
        let settings = Settings::for_test(json!({}));
        for day in 1..=365 {
            let now = at(Local.with_ymd_and_hms(2026, 1, 1, 12, 0, 0).unwrap() + Duration::days(day), 22);
            let morning = now + Duration::milliseconds(until_morning(&settings, now));
            assert_eq!((morning.hour(), morning.minute()), (6, 0), "{now}");
        }
    }

    #[test]
    fn finds_the_sunrise() {
        // Istanbul, 15 January 2026: 05:27 UTC.
        let day = Local.with_ymd_and_hms(2026, 1, 15, 12, 0, 0).unwrap();
        let rise = sunrise(day, (41.01, 28.98)).to_utc();
        let minutes = rise.hour() * 60 + rise.minute();
        assert!((324..=330).contains(&minutes), "{rise}");
        let place = json!({ "morningHour": "sunrise", "posLatitude": 89.0, "posLongitude": 0.0 });
        assert_eq!(hours(place, 0), 6.0);
    }
}
