//! The v16 -> v17 migration (quieting a new install, docs/ALERTS-PLAN.md slice Q) is purely additive. An install switched on in the
//! last week gets the first-day baseline; an older one is left as it was.

use rusqlite::Connection;
use syntrac_core::{DetectionStateRepository, HeldCounts, Timestamp, FIRST_DAY_MICROS};

use crate::migrations::MIGRATIONS;
use crate::SqliteStore;

const V16: usize = 16;
const DAY: i64 = 86_400 * 1_000_000;

fn now() -> i64 {
    let since_epoch = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap();
    i64::try_from(since_epoch.as_micros()).unwrap()
}

fn upgraded(switched_on: i64) -> (tempfile::TempDir, SqliteStore) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("syntrac.db");
    {
        let conn = Connection::open(&path).unwrap();
        conn.pragma_update(None, "journal_mode", "WAL").unwrap();
        for sql in &MIGRATIONS[..V16] {
            conn.execute_batch(sql).unwrap();
        }
        conn.pragma_update(None, "user_version", V16 as u32).unwrap();
        conn.execute("INSERT INTO detect_state (id, switched_on_at) VALUES (1, ?1)", [switched_on]).unwrap();
    }
    let store = SqliteStore::open(&path).unwrap();
    assert_eq!(store.schema_version().unwrap(), SqliteStore::LATEST_SCHEMA_VERSION);
    (dir, store)
}

#[test]
fn a_recent_install_gets_the_first_day_counted_from_its_switch_on() {
    let switched_on = now() - 2 * DAY;

    let (_dir, store) = upgraded(switched_on);

    let state = store.detection_state().unwrap().unwrap();
    assert_eq!(state.switched_on_at, Timestamp::from_micros(switched_on));
    assert_eq!(state.baseline_until, Some(Timestamp::from_micros(switched_on + FIRST_DAY_MICROS)));
    assert_eq!(state.held, HeldCounts::default());
}

#[test]
fn an_install_running_for_longer_than_a_week_keeps_judging_from_its_switch_on() {
    let switched_on = now() - 30 * DAY;

    let (_dir, store) = upgraded(switched_on);

    let state = store.detection_state().unwrap().unwrap();
    assert_eq!(state.baseline_until, None);
    assert_eq!(state.settled_at(), Timestamp::from_micros(switched_on));
}
