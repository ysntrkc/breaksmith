//! Remembers breaks for the statistics, in an SQLite file next to the preferences.
//!
//! Records are facts that never change once written, so files of several computers can be merged by
//! adding the records whose `id` is not there yet:
//! - every time a break window opens there is one record. All records of the same break, also after it
//!   was postponed or when it was shown on several computers, have the same `break_id`, and count once.
//! - leaving the desk is a record of its own kind, "away".
//! - times are UTC milliseconds. `utc_offset` says which day it was where the user was.
//! - `number` is only the order in which this computer got the records.

use crate::planner::Kind;
use rusqlite::{params, Connection, ErrorCode, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;

const DAY: i64 = 86_400_000;
const VERSION: i64 = 1;
const SCHEMA: &str = "
    CREATE TABLE records (
        number INTEGER PRIMARY KEY AUTOINCREMENT,
        id TEXT NOT NULL UNIQUE,
        break_id TEXT NOT NULL,
        device TEXT NOT NULL,
        kind TEXT NOT NULL,
        outcome TEXT NOT NULL,
        started_at INTEGER NOT NULL,
        ended_at INTEGER NOT NULL,
        planned INTEGER NOT NULL,
        utc_offset INTEGER NOT NULL
    );
    CREATE INDEX records_by_time ON records (started_at);
    CREATE INDEX records_by_break ON records (break_id);
    CREATE TABLE this_computer (device TEXT NOT NULL);
    INSERT INTO this_computer VALUES (lower(hex(randomblob(16))));
    PRAGMA user_version = 1;
";

/// Shorter absences, such as a look at the lock screen, are no rest.
const SHORTEST_ABSENCE: i64 = 60_000;
/// After longer ones the day was over. They are kept, but not shown.
const LONGEST_ABSENCE: i64 = 4 * 3_600_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Outcome {
    Postponed,
    Skipped,
    Completed,
}

impl Outcome {
    fn name(self) -> &'static str {
        match self {
            Outcome::Postponed => "postponed",
            Outcome::Skipped => "skipped",
            Outcome::Completed => "completed",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Rest {
    pub break_id: String,
    pub kind: Kind,
    pub outcome: Outcome,
    pub started: i64,
    pub ended: i64,
    pub planned: i64,
}

impl Rest {
    /// The screen was locked during this break and unlocked now. Who stayed away long enough took it.
    pub fn after_leaving(mut self, back: i64) -> Self {
        let end = self.started + self.planned;
        if back >= end {
            self.outcome = Outcome::Completed;
        }
        self.ended = back.min(end).max(self.ended);
        self
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Record {
    id: String,
    break_id: String,
    device: String,
    kind: String,
    outcome: String,
    started: i64,
    ended: i64,
    planned: i64,
    offset: i64,
}

/// Computers without a connection each record when the user was away from them. Only the time that is in
/// the records of both was spent away from all of them.
fn common_absences(records: Vec<Record>) -> Vec<Record> {
    let (mut absences, mut others): (Vec<_>, Vec<_>) = records.into_iter().partition(|record| record.kind == "away");
    absences.sort_by(|one, other| one.device.cmp(&other.device));
    let mut common: Vec<Record> = vec![];
    for computer in absences.chunk_by(|one, other| one.device == other.device) {
        let overlaps = |one: &Record, other: &Record| one.started < other.ended && other.started < one.ended;
        let is_alone = |record: &&Record, all: &[Record]| !all.iter().any(|other| overlaps(record, other));
        let shared = common.iter().flat_map(|one| {
            computer.iter().filter(move |other| overlaps(one, other)).map(move |other| {
                let later = if one.started > other.started { one } else { other };
                Record { ended: one.ended.min(other.ended), ..later.clone() }
            })
        });
        let alone = common.iter().filter(|record| is_alone(record, computer));
        let new = computer.iter().filter(|record| is_alone(record, &common));
        common = shared.chain(alone.chain(new).cloned()).collect();
    }
    common.retain(|record| record.ended - record.started >= SHORTEST_ABSENCE);
    // Every one of them counts, also when two are parts of the same record.
    for (number, record) in common.iter_mut().enumerate() {
        record.break_id = format!("away {number}");
    }
    others.append(&mut common);
    others
}

const COLUMNS: &str = "id, break_id, device, kind, outcome, started_at, ended_at, planned, utc_offset";

fn read_record(row: &rusqlite::Row) -> rusqlite::Result<Record> {
    Ok(Record {
        id: row.get(0)?,
        break_id: row.get(1)?,
        device: row.get(2)?,
        kind: row.get(3)?,
        outcome: row.get(4)?,
        started: row.get(5)?,
        ended: row.get(6)?,
        planned: row.get(7)?,
        offset: row.get(8)?,
    })
}

impl Record {
    fn rank(&self) -> (Option<Outcome>, i64) {
        let outcomes = [Outcome::Postponed, Outcome::Skipped, Outcome::Completed];
        (outcomes.into_iter().find(|outcome| outcome.name() == self.outcome), self.rested())
    }

    /// A break that waits to be finished by hand may stay open for hours.
    fn rested(&self) -> i64 {
        (self.ended - self.started).clamp(0, self.planned.max(0))
    }

    fn local(&self) -> i64 {
        self.started + self.offset
    }
}

pub struct History {
    connection: Option<Connection>,
}

fn open(path: &Path) -> rusqlite::Result<Connection> {
    let mut connection = Connection::open(path)?;
    let version: i64 = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if version == 0 {
        let change = connection.transaction()?;
        change.execute_batch(SCHEMA)?;
        change.commit()?;
    }
    Ok(connection)
}

/// How far local time was ahead of UTC at that moment, in milliseconds.
fn offset(time: i64) -> i64 {
    use chrono::{Local, Offset, TimeZone};
    let local = Local.timestamp_millis_opt(time).single();
    local.map_or(0, |local| local.offset().fix().local_minus_utc() as i64 * 1000)
}

impl History {
    /// Without a usable file the app works as usual and only remembers nothing.
    pub fn load(path: &Path) -> Self {
        if let Some(folder) = path.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        let mut result = open(path);
        if let Err(error) = &result {
            if matches!(error.sqlite_error_code(), Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt)) {
                crate::error!("the statistics file is damaged, starting a new one: {error}");
                let name = format!("statistics-damaged-{}.db", crate::app::now());
                result = match std::fs::rename(path, path.with_file_name(name)) {
                    Ok(()) => open(path),
                    Err(_) => result,
                };
            }
        }
        let connection = result.map_err(|error| crate::error!("could not open the statistics: {error}")).ok();
        let is_known = |connection: &Connection| {
            connection.query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0)) == Ok(VERSION)
        };
        if connection.as_ref().is_some_and(|connection| !is_known(connection)) {
            crate::error!("the statistics file is from a newer version of Breaksmith");
            return Self { connection: None };
        }
        Self { connection }
    }

    pub fn new_id(&self) -> String {
        let id = self.connection.as_ref().and_then(|connection| {
            connection.query_row("SELECT lower(hex(randomblob(16)))", [], |row| row.get(0)).ok()
        });
        id.unwrap_or_default()
    }

    fn add(&self, id: &str, break_id: &str, kind: &str, outcome: &str, times: [i64; 3]) {
        let Some(connection) = &self.connection else { return };
        let [started, ended, planned] = times;
        let result = connection.execute(
            "INSERT INTO records (id, break_id, device, kind, outcome, started_at, ended_at, planned, utc_offset)
             SELECT ?1, ?2, device, ?3, ?4, ?5, ?6, ?7, ?8 FROM this_computer LIMIT 1",
            params![id, break_id, kind, outcome, started, ended, planned, offset(started)],
        );
        if let Err(error) = result {
            crate::error!("could not save a break for the statistics: {error}");
        }
    }

    pub fn add_break(&self, rest: &Rest) {
        let kind = if rest.kind == Kind::Mini { "mini" } else { "long" };
        let times = [rest.started, rest.ended, rest.planned];
        self.add(&self.new_id(), &rest.break_id, kind, rest.outcome.name(), times);
    }

    pub fn add_absence(&self, started: i64, ended: i64) {
        if ended - started >= SHORTEST_ABSENCE {
            let id = self.new_id();
            self.add(&id, &id, "away", "away", [started, ended, 0]);
        }
    }

    // For sync

    /// The name of this computer in the records. A new file has a new one.
    pub fn device(&self) -> String {
        let query = "SELECT device FROM this_computer LIMIT 1";
        let device = self.connection.as_ref().map(|connection| connection.query_row(query, [], |row| row.get(0)));
        device.and_then(Result::ok).unwrap_or_default()
    }

    pub fn last_number(&self) -> i64 {
        let query = "SELECT coalesce(max(number), 0) FROM records";
        let number = self.connection.as_ref().map(|connection| connection.query_row(query, [], |row| row.get(0)));
        number.and_then(Result::ok).unwrap_or(0)
    }

    /// The next records after this one that this computer made, and up to `foreign` also the others.
    pub fn unsent(&self, after: i64, foreign: i64, limit: usize) -> Vec<(i64, Record)> {
        let Some(connection) = &self.connection else { return vec![] };
        let read = || -> rusqlite::Result<Vec<(i64, Record)>> {
            let mut statement = connection.prepare(&format!(
                "SELECT {COLUMNS}, number FROM records
                 WHERE number > ?1 AND (number <= ?2 OR device IN (SELECT device FROM this_computer))
                 ORDER BY number LIMIT ?3"
            ))?;
            let rows = statement.query_map(params![after, foreign, limit as i64], |row| Ok((row.get(9)?, read_record(row)?)))?;
            rows.collect()
        };
        read().unwrap_or_else(|error| {
            crate::error!("could not read the statistics for sync: {error}");
            vec![]
        })
    }

    /// Adds records of other computers. Returns true if some were new.
    pub fn merge(&self, records: &[Record]) -> bool {
        let Some(connection) = &self.connection else { return false };
        let add = || -> rusqlite::Result<bool> {
            let change = connection.unchecked_transaction()?;
            let mut added = 0;
            for record in records {
                added += change.execute(
                    &format!("INSERT OR IGNORE INTO records ({COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)"),
                    params![
                        record.id, record.break_id, record.device, record.kind, record.outcome,
                        record.started, record.ended, record.planned, record.offset
                    ],
                )?;
            }
            change.commit()?;
            Ok(added > 0)
        };
        add().unwrap_or_else(|error| {
            crate::error!("could not save breaks of other computers: {error}");
            false
        })
    }

    /// Everything that started on these days. Days are counted from 1970-01-01 in local time.
    fn read(&self, first: i64, last: i64) -> rusqlite::Result<Vec<Value>> {
        let Some(connection) = &self.connection else { return Ok(vec![]) };
        // A day more on both sides covers every time zone. Records of one break stay together.
        let mut statement = connection.prepare(&format!(
            "SELECT {COLUMNS} FROM records
             WHERE break_id IN (SELECT break_id FROM records WHERE started_at >= ?1 AND started_at < ?2)
             ORDER BY break_id"
        ))?;
        let rows = statement.query_map([(first - 1) * DAY, (last + 2) * DAY], read_record)?;
        let records = common_absences(rows.collect::<rusqlite::Result<Vec<_>>>()?);
        let mut found: Vec<(i64, Value)> = records
            .chunk_by(|one, other| one.break_id == other.break_id)
            .filter_map(|records| {
                let is_away = records[0].kind == "away";
                // The best outcome counts: postponed and then taken is taken.
                let record = records.iter().max_by_key(|record| record.rank())?;
                let day = record.local().div_euclid(DAY);
                let length = if is_away { record.ended - record.started } else { record.rested() };
                let is_shown = (first..=last).contains(&day) && !(is_away && length > LONGEST_ABSENCE);
                is_shown.then(|| {
                    (record.started, json!({
                        "day": day,
                        "time": record.local().rem_euclid(DAY),
                        "kind": record.kind,
                        "outcome": record.outcome,
                        "length": length,
                        "postponed": records.iter().any(|record| record.outcome == Outcome::Postponed.name())
                    }))
                })
            })
            .collect();
        found.sort_by_key(|(started, _)| *started);
        Ok(found.into_iter().map(|(_, record)| record).collect())
    }

    /// What the statistics page shows for these days, and the first day there is something for.
    pub fn between(&self, first: i64, last: i64) -> Value {
        let records = self.read(first, last).unwrap_or_else(|error| {
            crate::error!("could not read the statistics: {error}");
            vec![]
        });
        let first_day: Option<i64> = self.connection.as_ref().and_then(|connection| {
            let query = "SELECT started_at + utc_offset FROM records ORDER BY started_at LIMIT 1";
            connection.query_row(query, [], |row| row.get(0)).optional().ok().flatten()
        });
        json!({ "records": records, "firstDay": first_day.map(|time| time.div_euclid(DAY)) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    const MINUTE: i64 = 60_000;
    const NOON: i64 = 20_000 * DAY + DAY / 2;

    fn file(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("breaksmith-history-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder.join("statistics.db")
    }

    fn rest(break_id: &str, outcome: Outcome, started: i64, length: i64) -> Rest {
        Rest { break_id: break_id.into(), kind: Kind::Long, outcome, started, ended: started + length, planned: 5 * MINUTE }
    }

    fn records(history: &History) -> Vec<Value> {
        history.between(19_990, 20_010)["records"].as_array().unwrap().clone()
    }

    #[test]
    fn counts_a_postponed_break_once() {
        let history = History::load(&file("postponed"));
        history.add_break(&rest("a", Outcome::Postponed, NOON, 10_000));
        assert_eq!(records(&history)[0]["outcome"], "postponed");
        history.add_break(&rest("a", Outcome::Completed, NOON + 5 * MINUTE, 5 * MINUTE));
        history.add_break(&rest("b", Outcome::Skipped, NOON + 60 * MINUTE, MINUTE));
        let records = records(&history);
        assert_eq!(records.len(), 2);
        assert_eq!((&records[0]["outcome"], &records[0]["postponed"]), (&json!("completed"), &json!(true)));
        assert_eq!((&records[1]["outcome"], &records[1]["postponed"]), (&json!("skipped"), &json!(false)));
        assert_eq!((&records[0]["length"], &records[1]["length"]), (&json!(5 * MINUTE), &json!(MINUTE)));
    }

    #[test]
    fn counts_a_break_on_two_computers_once() {
        let history = History::load(&file("computers"));
        history.add_break(&rest("a", Outcome::Skipped, NOON, MINUTE));
        history.add_break(&rest("a", Outcome::Completed, NOON + 10, 5 * MINUTE));
        history.add_break(&rest("a", Outcome::Completed, NOON + 20, 5 * MINUTE));
        let records = records(&history);
        assert_eq!(records.len(), 1);
        assert_eq!((&records[0]["outcome"], &records[0]["length"]), (&json!("completed"), &json!(5 * MINUTE)));
    }

    #[test]
    fn does_not_count_waiting_for_the_finish_button_as_rest() {
        let history = History::load(&file("waiting"));
        history.add_break(&rest("a", Outcome::Completed, NOON, 90 * MINUTE));
        assert_eq!(records(&history)[0]["length"], 5 * MINUTE);
    }

    #[test]
    fn shows_absences_that_are_neither_a_moment_nor_the_night() {
        let history = History::load(&file("absences"));
        history.add_absence(NOON, NOON + 30_000);
        history.add_absence(NOON + MINUTE, NOON + 46 * MINUTE);
        history.add_absence(NOON + 6 * 60 * MINUTE, NOON + 20 * 60 * MINUTE);
        let records = records(&history);
        assert_eq!(records.len(), 1);
        assert_eq!((&records[0]["kind"], &records[0]["length"]), (&json!("away"), &json!(45 * MINUTE)));
    }

    #[test]
    fn counts_a_break_behind_the_lock_screen_when_its_time_passed() {
        let left = rest("a", Outcome::Skipped, NOON, MINUTE);
        let early = left.clone().after_leaving(NOON + 2 * MINUTE);
        assert_eq!((early.outcome, early.ended), (Outcome::Skipped, NOON + 2 * MINUTE));
        let late = left.after_leaving(NOON + 60 * MINUTE);
        assert_eq!((late.outcome, late.ended), (Outcome::Completed, NOON + 5 * MINUTE));
    }

    #[test]
    fn uses_the_day_it_was_for_the_user() {
        let history = History::load(&file("days"));
        history.add_break(&rest("a", Outcome::Completed, 20_000 * DAY + 22 * 60 * MINUTE, 5 * MINUTE));
        let connection = history.connection.as_ref().unwrap();
        connection.execute("UPDATE records SET utc_offset = ?1", [3 * 60 * MINUTE]).unwrap();
        assert_eq!(history.between(20_000, 20_000)["records"], json!([]));
        let found = history.between(20_001, 20_001);
        assert_eq!(found["records"][0]["time"], 60 * MINUTE);
        assert_eq!(found["firstDay"], 20_001);
    }

    #[test]
    fn keeps_records_and_the_computer_when_opened_again() {
        let path = file("again");
        let history = History::load(&path);
        history.add_break(&rest("a", Outcome::Completed, NOON, 5 * MINUTE));
        let first = history.device();
        drop(history);
        let history = History::load(&path);
        assert_eq!((records(&history).len(), history.device()), (1, first));
    }

    #[test]
    fn counts_only_time_away_from_all_computers() {
        let one = History::load(&file("away-one"));
        let other = History::load(&file("away-other"));
        one.add_absence(NOON, NOON + 60 * MINUTE);
        other.add_absence(NOON + 10 * MINUTE, NOON + 20 * MINUTE);
        other.add_absence(NOON + 30 * MINUTE, NOON + 90 * MINUTE);
        other.add_absence(NOON + 100 * MINUTE, NOON + 105 * MINUTE);
        one.merge(&other.unsent(0, 0, 10).into_iter().map(|(_, record)| record).collect::<Vec<_>>());
        let lengths: Vec<_> = records(&one).iter().map(|record| record["length"].as_i64().unwrap() / MINUTE).collect();
        assert_eq!(lengths, [10, 30, 5]);
    }

    #[test]
    fn works_without_a_usable_file() {
        let path = file("damaged");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "this is no database, but long enough to look at".repeat(40)).unwrap();
        let history = History::load(&path);
        history.add_break(&rest("a", Outcome::Completed, NOON, 5 * MINUTE));
        assert_eq!(records(&history).len(), 1);
        assert_eq!(std::fs::read_dir(path.parent().unwrap()).unwrap().count(), 2);

        history.connection.as_ref().unwrap().execute_batch("PRAGMA user_version = 9").unwrap();
        drop(history);
        let history = History::load(&path);
        history.add_break(&rest("b", Outcome::Completed, NOON, 5 * MINUTE));
        assert_eq!(history.between(0, 30_000), json!({ "records": [], "firstDay": null }));
        assert_eq!(std::fs::read_dir(path.parent().unwrap()).unwrap().count(), 2);
    }
}
