# Phase Q: a quiet start on a new machine

Slice Q of `docs/ALERTS-PLAN.md` (approved 2026-11-29). Problem found by the user after installing on a new Windows laptop: Findings
filled with normal Windows files.

## What was measured first (a copy of the laptop's database)
About 31 hours after the switch-on: 164 open findings (121 new programs, 43 new start entries), none suspicious. A first sample of
162 showed 156 raised in the first 24 hours, 24 start entries from per-user services renamed at sign-in, and 37 raised before the
file had been read.

## What changed
- **Microsoft's own programs by evidence** (`windows_component.rs`, collector `file_trust.rs`): the collector now records whether a
  signature's chain ends at a Microsoft root. No list of files.
- **Per-user services** are recorded under their own name (`launch_services.rs`); earlier suffixed entries are folded in.
- **A new program waits** for its file to be read (at most one hour).
- **First-day baseline** of 24 hours for merely unusual findings; the review screen offers the first day's programs.
- **Held-back candidates** are counted and shown; open findings they cover are resolved (never one the user decided about).
- An update of a product already here now closes a finding raised about it before its file could be read.
- Schema v17 (additive).

## Tests (written first for the core rules)
Core `quiet_start.rs` (new) and `new_owner.rs`; contracts for findings and launch records (both stores); sweep test; collector tests
on real Windows files (catalog and embedded, five signers); migration `migration_v17_tests`; frontend `Findings.test.tsx`.
Existing tests changed because behaviour changed: the review now includes the first day, an unread program is not raised at once,
and an update is reported as held back instead of being left out.

## Rehearsal (copy of the live database, a temporary example, removed afterwards)
Re-read the files, swept the services and ran detection twice: open findings 164 -> 11, 130 resolved by the rules (the rest closed by
folding service names), 99 held as first day and 33 as Microsoft programs, and the second run changed nothing. The 11 left: one
program and six start entries that appeared after the first day (two of them from developer tools installed for this work), and four
start entries recorded on the first day that have since been removed or changed their start type.

## Limits
- A validly signed rogue program present or installed on the first day shows only in the review.
- First-day start entries, accounts and network owners are counted, not listed in the review.
- An open finding whose entry has since disappeared stays open, as before.
- The pattern `script_helper_first_network_use` still counts from the switch-on; on a new machine with patterns switched on it can
  be noisy in the first day.
- The lint step of `verify.ps1` fails on Rust 1.100 on code this slice did not touch.

## 0.8.1: what the first real upgrade showed (2026-11-30)
The installer upgrade of the laptop worked (copy, schema 16 -> 17, check, copy removed), and open findings went from 164 to 12.
Then the first sweep's fold of per-user service names failed with "database is locked": it read before it wrote, which fails at once
when another connection is writing. The sweep itself had already been recorded, so for ten minutes 24 services looked new, a
detection run raised them, and once the fold succeeded nothing would close them.

- `record_sweep` records and folds in one transaction that takes the write lock at its start (`launch_sweep.rs`: a lock test of
  the fold failed on the 0.8.0 code, and a fold that fails now leaves nothing behind).
- `start_entry_end.rs` and `Detector::ended`: open, undecided, merely unusual start entry findings that no longer say something
  true are resolved. This also closes five older leftovers (four entries gone, one first-day driver service whose new file first
  ran after the first day), which the user asked for.
- No schema change (v17).
- Rehearsal on a copy of the live database (temporary example, removed): 29 findings resolved, 8 left open, a second run changed
  nothing. Left: six start entries added after the first day, one program, and one `new_account` finding caused by running the
  service program by hand during the check.
- Not done: other transactions that read before they write were not changed (a detection run under 0.7.1 failed the same way once;
  it is retried at the next interval).
