# Phase D3: Settings, "Data location" (2026-12-22)

Asked for by the owner: changing `database-path.txt` after an install is undone when the app starts, so the app should offer the setting.

## Why the file kept resetting
`database-path.txt` is only the app's memory of the path the collector reports over its pipe (`db_location.rs`); the app overwrites it whenever
the collector answers. The setting that counts is `database_path` in the collector's `service.toml`. Editing the file alone also leaves the
collector writing to the old place: on the owner's machine the database had been copied by hand while `service.toml` still named the old drive
and the service was stopped.

## What changed
- `app/src-tauri/src/data_move.rs` (new): `data_location` (path, size with its write-ahead log, free room on the drive), `target_folder` (only a
  plain absolute folder on a drive letter is accepted; anything a shell could read as more than a name is refused), `run_move` (a folder that
  already holds `data\syntrac.db` is used as it is, otherwise it is a copy), `PowerShellRunner`. Commands `get_data_location` and `move_data`.
- `scripts/deploy/move-data-from-app.ps1` (new, shipped in the installer): the app's entry point. Checks run directly; the real move runs
  `move-data.ps1` elevated (the Windows prompt) with its output kept in a file, and writes `{state, lines}` for the app.
- `scripts/deploy/move-data.ps1`: new `-UseExisting` (a database already at the target: health check instead of copy and compare).
- `app/src`: Settings page ("Data location": facts, folder box, **Check the folder**, **Move the data** offered only for the folder that was
  checked), sidebar entry, `settingsTypes.ts`, `api.dataLocation` / `api.moveData`, fake data, `theme/settings.css`.
- Tests, first: eight Rust tests (`tests/data_move.rs`, with a stand-in runner so nothing is copied and no prompt appears), one unit test, nine
  page tests, one App navigation test. Docs: `docs/USER-GUIDE.md`.

## Things to know
- The app does not move anything itself and has no new way into the collector: moving needs administrator rights, so it goes through the Windows
  prompt, and the pipe gained no request.
- No folder picker (no dialog plugin added); the folder is typed.
- A check and a move that copy each integrity-check the database first, which takes long on a multi-gigabyte file. (0.9.1: a database already in the folder is only opened and its schema read.)
- Not run here: the elevated move itself (it needs the prompt and changes the live service).

## 0.9.1 follow-up: quick look at a database copied by hand
- Found on the user's machine: the full integrity check of a 5.7 GB database on a spinning disk ran ~1 MB/s (about an hour), once for the check and again for the move, plus a third full read after the switch to count rows.
- `scripts/deploy/data-root.ps1`: `Test-DatabaseOpens` (exit code, schema line, not newer than the program). Tests first in `data-root.tests.ps1` (six cases).
- `scripts/deploy/move-data.ps1`: with `-UseExisting` the check is `--db-schema` (0.3 s on that database); the after-switch row count is skipped. Copying still uses the full check and compare.
- Trade-off: the pages of a hand-copied database are not all read; `syntrac-service --check-db <file>` is the full check, and the service opens the file when it starts.

## 0.9.2: progress while a check or move runs
- Found on the user's machine: a check of a 6.2 GB database on a spinning disk ran for hours with nothing on the page to say it was working.
- Script: `Write-MoveProgress` (a small JSON file written whole and moved into place), `Invoke-CollectorWithProgress` (the collector's own run, its
  progress measured from outside as bytes read against the file size, capped below 100%) and `Copy-FileWithProgress` (exact bytes) in
  `scripts/deploy/data-root.ps1`, tests first in `data-root.tests.ps1`. `move-data.ps1` takes `-ProgressFile` and names each step; the wrapper passes it on.
- App: `data_move::{MoveProgress, progress_file, read_progress}` and the `move_progress` command (a missing or half-written file is "nothing yet"); the
  runner clears the file before and after a run. Page: `MoveProgress` (step, bar, percent, bytes, time so far, a reassurance after two minutes),
  `useMoveProgress` (reads every 1.5 s, starts from nothing each run). No new pipe request; the app only reads a file the script wrote.
