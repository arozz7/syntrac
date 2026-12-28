//! Settings, "Data location": where the database is, and moving it to another folder.
//!
//! The app is unelevated and reads the database read-only, while moving the data needs administrator rights (it stops the service and
//! rewrites its configuration). So the app never moves anything itself: it checks the folder the user typed, then runs the installed
//! `move-data-from-app.ps1`, which asks Windows for administrator rights (the usual prompt) and runs `move-data.ps1`. That script
//! copies and proves the copy before it switches, and puts everything back if a step fails. Nothing is deleted.
//!
//! The folder text goes to the script as one program argument (never through a shell line), and only plain folder names are accepted.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

/// Where the installer puts the script, relative to the folder of the installed program.
const SCRIPT_PATH: [&str; 4] = ["setup", "scripts", "deploy", "move-data-from-app.ps1"];
const DATABASE_FILE: [&str; 2] = ["data", "syntrac.db"];
const MAX_FOLDER_CHARS: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DataLocationView {
    pub database_path: String,
    /// The database file and its write-ahead log.
    pub database_bytes: u64,
    /// Free room on the drive the database is on; None when Windows could not say.
    pub drive_free_bytes: Option<u64>,
    pub database_found: bool,
    /// False in a build that was not installed (no script next to it), for example the demo.
    pub move_available: bool,
}

/// What the page shows about the database. `free` and `move_available` are looked up by the caller (they touch the machine).
pub fn data_location(database: &Path, free: Option<u64>, move_available: bool) -> DataLocationView {
    let size = |path: &Path| std::fs::metadata(path).map(|meta| meta.len()).unwrap_or(0);
    let mut log = database.as_os_str().to_owned();
    log.push("-wal");
    DataLocationView {
        // The collector's config writes forward slashes; shown as one Windows path.
        database_path: database.display().to_string().replace('/', "\\"),
        database_bytes: size(database) + size(Path::new(&log)),
        drive_free_bytes: free,
        database_found: database.is_file(),
        move_available,
    }
}

/// Free bytes on the drive that holds `path` (what the signed-in user may use); None when it cannot be asked.
pub fn drive_free_bytes(path: &Path) -> Option<u64> {
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

    let folder = path.parent().unwrap_or(path);
    let wide: Vec<u16> = folder.as_os_str().to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
    let mut free: u64 = 0;
    // SAFETY: `wide` is a NUL-terminated string that lives through the call, and `free` is a valid place for the answer.
    let asked = unsafe { GetDiskFreeSpaceExW(PCWSTR(wide.as_ptr()), Some(&mut free), None, None) };
    asked.ok().map(|()| free)
}

/// The move script of an installed program, or None when there is none (a build that was not installed).
pub fn locate_script(program_folder: &Path) -> Option<PathBuf> {
    let script = SCRIPT_PATH.iter().fold(program_folder.to_path_buf(), |path, part| path.join(part));
    script.is_file().then_some(script)
}

/// A folder worth passing on: a plain absolute path on a drive letter, written with backslashes, without a trailing separator.
/// Anything a shell could read as more than a name is refused, so the text can never become a command.
pub fn target_folder(text: &str) -> Result<String, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("Type the folder to keep the data in, for example D:\\Syntrac.".into());
    }
    if text.chars().count() > MAX_FOLDER_CHARS {
        return Err("That folder path is too long.".into());
    }
    if text.starts_with("\\\\") || text.starts_with("//") {
        return Err("A network folder is not allowed: the data must be on a disk inside this machine.".into());
    }
    let normal = text.replace('/', "\\");
    let mut chars = normal.chars();
    let drive_ok = chars.next().is_some_and(|c| c.is_ascii_alphabetic()) && chars.next() == Some(':');
    if !drive_ok || chars.next() != Some('\\') {
        return Err("Use a full path that starts with a drive letter, for example D:\\Syntrac.".into());
    }
    let allowed = |c: char| c.is_alphanumeric() || matches!(c, ' ' | '.' | '-' | '_' | '(' | ')' | '\\' | ':');
    if let Some(bad) = normal.chars().find(|c| !allowed(*c)) {
        return Err(format!("The character {bad:?} is not allowed in the folder name."));
    }
    let trimmed = normal.trim_end_matches('\\');
    let parts: Vec<&str> = trimmed[3.min(trimmed.len())..].split('\\').collect();
    if trimmed.len() <= 2 || parts.iter().all(|part| part.is_empty()) {
        return Err("Choose a folder on the drive, not the drive itself.".into());
    }
    if parts.iter().any(|part| part.is_empty() || part.chars().all(|c| c == '.')) {
        return Err("The folder path may not contain empty parts, \".\" or \"..\".".into());
    }
    if trimmed[2..].contains(':') {
        return Err("The character ':' is only allowed after the drive letter.".into());
    }
    Ok(trimmed.to_owned())
}

/// What the script will do with the folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MoveMode {
    /// Copy the database there, prove the copy, switch.
    Copy,
    /// A database is already in the folder (copied by hand): check it and switch, copying nothing.
    UseExisting,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MoveState {
    /// A check only: the move would work.
    Checked,
    Moved,
    Failed,
    /// The administrator prompt was declined.
    Cancelled,
    /// This build has no script to run.
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MoveOutcome {
    pub state: MoveState,
    pub mode: Option<MoveMode>,
    /// What the script said, to show as it is.
    pub lines: Vec<String>,
}

impl MoveOutcome {
    fn failed(message: impl Into<String>) -> Self {
        Self { state: MoveState::Failed, mode: None, lines: vec![message.into()] }
    }
}

/// Does the moving. A stand-in in the tests; [`PowerShellRunner`] for real.
pub trait MoveRunner: Send + Sync {
    fn run(&self, folder: &str, mode: MoveMode, dry_run: bool) -> MoveOutcome;
}

/// Checks the folder, decides the mode, hands over to the runner. `dry_run` only checks.
pub fn run_move(runner: &dyn MoveRunner, folder_text: &str, dry_run: bool) -> MoveOutcome {
    let folder = match target_folder(folder_text) {
        Ok(folder) => folder,
        Err(reason) => return MoveOutcome::failed(reason),
    };
    let holds_database = DATABASE_FILE.iter().fold(PathBuf::from(&folder), |path, part| path.join(part)).is_file();
    let mode = if holds_database { MoveMode::UseExisting } else { MoveMode::Copy };
    let mut outcome = runner.run(&folder, mode, dry_run);
    outcome.mode.get_or_insert(mode);
    outcome
}

/// How far a running check or move has got, as the script last wrote it. The script rewrites one small file; the page reads it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MoveProgress {
    /// What it is doing now, for example "Copying the database".
    pub label: String,
    #[serde(alias = "done")]
    pub done_bytes: u64,
    /// 0 when the size of the step's work is not known.
    #[serde(alias = "total")]
    pub total_bytes: u64,
    /// True when `done_bytes` is a guess: the integrity check says nothing until it ends, so the script measures what it has read.
    #[serde(default)]
    pub estimate: bool,
}

/// The file the script reports progress in: in the temporary folder, named for this run of the program, so two programs never share one.
pub fn progress_file() -> PathBuf {
    std::env::temp_dir().join(format!("syntrac-move-progress-{}.json", std::process::id()))
}

/// What the script has reported so far; None when it has not yet, or the file is being rewritten (a half-written file is waited out).
pub fn read_progress(path: &Path) -> Option<MoveProgress> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
}

/// What the wrapper script writes for the app to read.
#[derive(Deserialize)]
struct ScriptResult {
    state: MoveState,
    #[serde(default)]
    lines: Vec<String>,
}

pub struct PowerShellRunner {
    pub script: PathBuf,
}

/// CREATE_NO_WINDOW: the script runs without a console window of its own (the administrator prompt is Windows' own).
const NO_WINDOW: u32 = 0x0800_0000;

impl MoveRunner for PowerShellRunner {
    fn run(&self, folder: &str, mode: MoveMode, dry_run: bool) -> MoveOutcome {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|since| since.as_nanos())
            .unwrap_or_default();
        let result_file = std::env::temp_dir().join(format!("syntrac-move-{}-{stamp}.json", std::process::id()));
        let progress = progress_file();
        let _ = std::fs::remove_file(&progress);
        let mut command = Command::new("powershell.exe");
        command
            .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(&self.script)
            .arg("-NewDataDir")
            .arg(folder)
            .arg("-ResultFile")
            .arg(&result_file)
            .arg("-ProgressFile")
            .arg(&progress);
        if mode == MoveMode::UseExisting {
            command.arg("-UseExisting");
        }
        if dry_run {
            command.arg("-DryRun");
        }
        std::os::windows::process::CommandExt::creation_flags(&mut command, NO_WINDOW);
        let started = command.output();
        let text = std::fs::read_to_string(&result_file);
        let _ = std::fs::remove_file(&result_file);
        let _ = std::fs::remove_file(&progress);
        match (
            started,
            text.ok().and_then(|text| serde_json::from_str::<ScriptResult>(text.trim_start_matches('\u{feff}')).ok()),
        ) {
            (_, Some(result)) => MoveOutcome { state: result.state, mode: Some(mode), lines: result.lines },
            (Err(error), None) => MoveOutcome::failed(format!("Could not start PowerShell: {error}")),
            (Ok(_), None) => MoveOutcome::failed("The move script gave no result."),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_script_result_reads_the_states_the_script_writes() {
        let text = r#"{"state":"cancelled","lines":["You did not allow it."]}"#;
        let result: ScriptResult = serde_json::from_str(text).unwrap();
        assert_eq!(result.state, MoveState::Cancelled);
        assert_eq!(result.lines, ["You did not allow it."]);
        assert!(serde_json::from_str::<ScriptResult>(r#"{"state":"exploded"}"#).is_err());
    }
}
