//! Which open `new_start_entry` findings no longer say something true, so they close by themselves (docs/ALERTS-PLAN.md,
//! slice Q). Pure: the facts and the findings go in, the ids come out.
//!
//! A merely unusual finding ends when its entry
//! - was already there when detection was switched on (so it was never new), or
//! - dates from the first day, which is the baseline, and its program as read now gives no reason for a closer look, or
//! - is gone from the machine. Not a RunOnce entry: it goes away by running, which is what the finding is about.
//!
//! Nothing suspicious ends by itself, and an entry that is not on record is left alone: nothing is known about it.

use std::collections::HashMap;

use crate::exe_location::classify_location;
use crate::findings::{Finding, Tier};
use crate::findings_run::clean_key;
use crate::launchers::{LauncherKind, LauncherSeen};
use crate::new_things::{concerns, start_entry_subject, NewThingsFacts, NEW_START_ENTRY};
use crate::rollup::Executable;

/// The ids among `open` of the start entry findings that have ended. The caller passes only open findings the user never
/// decided about.
pub fn ended_start_entries(facts: &NewThingsFacts<'_>, open: &[Finding]) -> Vec<i64> {
    let mut recorded: HashMap<String, (&Executable, &LauncherSeen)> = HashMap::new();
    for (exe, entries) in facts.launchers {
        for entry in entries {
            // Findings keep their subject cleaned, so the record's is cleaned the same way.
            if let Some(subject) = clean_key(&start_entry_subject(exe, entry)) {
                recorded.insert(subject, (exe, entry));
            }
        }
    }
    open.iter()
        .filter(|finding| finding.kind == NEW_START_ENTRY && finding.tier == Tier::Unusual)
        .filter(|finding| recorded.get(&finding.subject).is_some_and(|(exe, entry)| has_ended(facts, exe, entry)))
        .map(|finding| finding.id)
        .collect()
}

fn has_ended(facts: &NewThingsFacts<'_>, exe: &Executable, entry: &LauncherSeen) -> bool {
    if entry.first_seen < facts.since {
        return true;
    }
    if !entry.current {
        return entry.kind != LauncherKind::RunOnce;
    }
    if entry.first_seen >= facts.settled {
        return false;
    }
    let file = facts
        .entries
        .iter()
        .find(|known| known.exe.key == exe.key)
        .and_then(|known| known.record.as_ref())
        .and_then(|record| record.facts.as_ref());
    concerns(file, classify_location(&exe.path)).is_empty()
}
