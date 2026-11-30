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
