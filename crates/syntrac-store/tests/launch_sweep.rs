//! One sweep of the start entries against a real database file that other parts of the service write to at the same time.

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use rusqlite::Connection;
use syntrac_core::{Executable, LauncherKind, LauncherObservation, LauncherRepository, Timestamp};
use syntrac_store::SqliteStore;

const HOST: &str = r"C:\Windows\System32\svchost.exe";

fn at(micros: i64) -> Timestamp {
    Timestamp::from_micros(micros)
}

fn service(location: &str) -> LauncherObservation {
    LauncherObservation {
        exe: Executable::from_path(HOST).unwrap(),
        kind: LauncherKind::ServiceAuto,
        location: location.to_owned(),
        detail: "automatic".to_owned(),
        arguments: String::new(),
    }
}

fn database() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("syntrac.db");
    (dir, path)
}

/// Another part of the service writing: holds the write lock for a moment. Returns once the lock is held.
fn hold_the_write_lock(path: &Path) -> JoinHandle<()> {
    let (locked, is_locked) = mpsc::channel();
    let path = path.to_owned();
    let writer = thread::spawn(move || {
        let conn = Connection::open(path).unwrap();
        conn.execute_batch("BEGIN IMMEDIATE").unwrap();
        locked.send(()).unwrap();
        thread::sleep(Duration::from_millis(400));
        conn.execute_batch("COMMIT").unwrap();
    });
    is_locked.recv().unwrap();
    writer
}

/// A logon session's names recorded earlier, and what the next sweep reads.
fn recorded_under_a_session_name(store: &mut SqliteStore) -> ([LauncherObservation; 1], [String; 1]) {
    store.record_launchers(&[service("UserSvc_1a")], &[LauncherKind::ServiceAuto], at(10)).unwrap();
    ([service("UserSvc")], ["UserSvc".to_owned()])
}

fn locations(store: &SqliteStore) -> Vec<(String, Timestamp)> {
    store.launchers_of(HOST).unwrap().into_iter().map(|seen| (seen.location, seen.first_seen)).collect()
}

#[test]
fn a_sweep_waits_for_another_writer_instead_of_failing() {
    let (_dir, path) = database();
    let mut store = SqliteStore::open(&path).unwrap();
    let other = hold_the_write_lock(&path);

    let written = store.record_launchers(&[service("UserSvc")], &[LauncherKind::ServiceAuto], at(10));

    other.join().unwrap();
    assert_eq!(written.expect("the sweep waited for the lock").written, 1);
}

#[test]
fn a_sweep_that_folds_waits_for_another_writer_too() {
    let (_dir, path) = database();
    let mut store = SqliteStore::open(&path).unwrap();
    let (rows, bases) = recorded_under_a_session_name(&mut store);
    let other = hold_the_write_lock(&path);

    let written = store.record_sweep(&rows, &[LauncherKind::ServiceAuto], &bases, at(20));

    other.join().unwrap();
    assert_eq!(written.expect("the sweep waited for the lock").folded, 1);
    assert_eq!(locations(&store), vec![("UserSvc".to_owned(), at(10))]);
}

#[test]
fn a_sweep_that_cannot_fold_records_nothing_at_all() {
    let (_dir, path) = database();
    let mut store = SqliteStore::open(&path).unwrap();
    let (rows, bases) = recorded_under_a_session_name(&mut store);
    // The merge fails half way: the old entry cannot be removed.
    Connection::open(&path)
        .unwrap()
        .execute_batch(
            "CREATE TRIGGER no_fold BEFORE DELETE ON executable_launchers BEGIN SELECT RAISE(ABORT, 'no'); END",
        )
        .unwrap();

    let written = store.record_sweep(&rows, &[LauncherKind::ServiceAuto], &bases, at(20));

    assert!(written.is_err());
    // The service is not there under its own name, so nothing can take it for new.
    assert_eq!(locations(&store), vec![("UserSvc_1a".to_owned(), at(10))]);
}
