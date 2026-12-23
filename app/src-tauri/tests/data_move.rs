//! Settings, "Data location": what is shown about the database and how a move is asked for. The move itself is a script run
//! elevated; these tests use a stand-in runner, so nothing is copied and nothing asks for administrator rights.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use syntrac_app_lib::data_move::{
    data_location, locate_script, run_move, target_folder, MoveMode, MoveOutcome, MoveRunner, MoveState,
};

/// Remembers what it was asked and answers with a fixed outcome.
struct Recorder {
    asked: Mutex<Vec<(String, MoveMode, bool)>>,
    answer: MoveOutcome,
}

impl Recorder {
    fn answering(state: MoveState) -> Self {
        Self { asked: Mutex::new(Vec::new()), answer: MoveOutcome { state, mode: None, lines: vec!["ran".into()] } }
    }
    fn asked(&self) -> Vec<(String, MoveMode, bool)> {
        self.asked.lock().unwrap().clone()
    }
}

impl MoveRunner for Recorder {
    fn run(&self, folder: &str, mode: MoveMode, dry_run: bool) -> MoveOutcome {
        self.asked.lock().unwrap().push((folder.to_owned(), mode, dry_run));
        self.answer.clone()
    }
}

#[test]
fn a_folder_on_a_drive_is_accepted_and_written_with_backslashes() {
    assert_eq!(target_folder(r"D:\Syntrac"), Ok(r"D:\Syntrac".to_owned()));
    assert_eq!(target_folder("  d:/Data/Syntrac/ "), Ok(r"d:\Data\Syntrac".to_owned()));
    assert_eq!(target_folder(r"E:\My Data (old)\syn-trac_1.2"), Ok(r"E:\My Data (old)\syn-trac_1.2".to_owned()));
}

#[test]
fn anything_that_is_not_a_plain_folder_on_a_drive_is_refused_with_a_reason() {
    for bad in [
        "",
        "   ",
        "Syntrac",
        r"data\Syntrac",
        r"\\server\share\Syntrac",
        r"D:",
        r"D:Syntrac",
        r"D:\Syntrac\..\Other",
        r"D:\.\Syntrac",
        r"D:\Syn'trac",
        r#"D:\Syn"trac"#,
        r"D:\Syn`trac",
        r"D:\a;b",
        r"D:\a&b",
        r"D:\a|b",
        r"D:\$env",
        r"D:\a%b",
        "D:\\a\nb",
    ] {
        let verdict = target_folder(bad);
        assert!(verdict.is_err(), "{bad:?} should be refused, got {verdict:?}");
        assert!(!verdict.unwrap_err().is_empty());
    }
}

#[test]
fn a_very_long_folder_is_refused() {
    assert!(target_folder(&format!(r"D:\{}", "a".repeat(300))).is_err());
}

#[test]
fn a_folder_that_already_holds_a_database_is_used_as_it_is_and_an_empty_one_gets_a_copy() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("Syntrac");
    let runner = Recorder::answering(MoveState::Checked);

    run_move(&runner, &root.display().to_string(), true);
    std::fs::create_dir_all(root.join("data")).unwrap();
    std::fs::write(root.join("data").join("syntrac.db"), b"x").unwrap();
    run_move(&runner, &root.display().to_string(), true);

    let modes: Vec<MoveMode> = runner.asked().into_iter().map(|(_, mode, _)| mode).collect();
    assert_eq!(modes, vec![MoveMode::Copy, MoveMode::UseExisting]);
}

#[test]
fn a_refused_folder_never_reaches_the_runner() {
    let runner = Recorder::answering(MoveState::Moved);
    let outcome = run_move(&runner, r"D:\a;b", false);
    assert_eq!(outcome.state, MoveState::Failed);
    assert!(!outcome.lines.is_empty());
    assert!(runner.asked().is_empty());
}

#[test]
fn the_runner_is_told_whether_this_is_only_a_check_and_its_answer_carries_the_mode() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().display().to_string();
    let runner = Recorder::answering(MoveState::Moved);

    let outcome = run_move(&runner, &folder, false);

    assert_eq!(outcome.state, MoveState::Moved);
    assert_eq!(outcome.mode, Some(MoveMode::Copy));
    assert!(!runner.asked()[0].2);
    assert_eq!(run_move(&runner, &folder, true).mode, Some(MoveMode::Copy));
    assert!(runner.asked()[1].2);
}

#[test]
fn the_location_view_gives_the_size_with_its_write_ahead_log_and_says_when_the_file_is_missing() {
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("syntrac.db");
    std::fs::write(&database, vec![0u8; 1000]).unwrap();
    std::fs::write(dir.path().join("syntrac.db-wal"), vec![0u8; 24]).unwrap();

    let view = data_location(&database, Some(5_000), true);
    assert_eq!(view.database_bytes, 1024);
    assert_eq!(view.drive_free_bytes, Some(5_000));
    assert!(view.database_found);
    assert!(view.move_available);
    assert_eq!(view.database_path, database.display().to_string());

    let missing = data_location(&dir.path().join("none.db"), None, false);
    assert!(!missing.database_found);
    assert_eq!(missing.database_bytes, 0);
    assert!(!missing.move_available);
}

#[test]
fn the_database_path_is_shown_with_backslashes_even_when_the_collector_reports_it_with_slashes() {
    // The collector's config uses forward slashes; the page should read as one Windows path.
    let view = data_location(Path::new("O:/Syntrac/data/syntrac.db"), None, true);
    assert_eq!(view.database_path, r"O:\Syntrac\data\syntrac.db");
}

#[test]
fn the_move_script_is_found_next_to_the_installed_program_and_nowhere_else() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(locate_script(dir.path()), None);

    let folder = dir.path().join("setup").join("scripts").join("deploy");
    std::fs::create_dir_all(&folder).unwrap();
    let script: PathBuf = folder.join("move-data-from-app.ps1");
    std::fs::write(&script, "# stand-in").unwrap();
    assert_eq!(locate_script(dir.path()), Some(script));
    assert!(Path::new(&locate_script(dir.path()).unwrap()).is_absolute());
}
