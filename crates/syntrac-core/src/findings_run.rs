//! One detection run: ask every detector what it found, clean it, reconcile it with what is stored and what the user said is
//! expected, and write the result (docs/ALERTS-PLAN.md, F1). The detectors and the stores are ports, so the whole loop runs in
//! memory with fakes.

use std::collections::HashSet;

use crate::clean_text::clean_text;
use crate::findings::{
    reconcile, Candidate, Expectation, Finding, FindingStatus, FindingWrite, HeldCounts, NewExpectation,
    ReconcileSettings,
};
use crate::ports::RepoError;
use crate::time::Timestamp;

const MAX_TITLE_CHARS: usize = 120;
const MAX_TEXT_CHARS: usize = 300;
const MAX_EVIDENCE_LINES: usize = 12;
const MAX_KEY_CHARS: usize = 600;
/// How many open findings (the most recently seen) a run asks the detectors about: a bound, far above a normal list.
const MAX_OPEN_CHECKED: usize = 5_000;

/// Where findings are kept.
pub trait FindingRepository {
    /// Newest activity first; `None` for every status.
    fn findings(&self, status: Option<FindingStatus>, limit: usize) -> Result<Vec<Finding>, RepoError>;

    fn finding(&self, id: i64) -> Result<Option<Finding>, RepoError>;

    /// The stored findings (any status) with one of these dedupe keys.
    fn findings_for_keys(&self, keys: &[String]) -> Result<Vec<Finding>, RepoError>;

    /// Applies the writes of one run in one transaction.
    fn apply_writes(&mut self, writes: &[FindingWrite]) -> Result<(), RepoError>;

    /// Sets the status the user chose. `false` when there is no such finding.
    fn set_status(
        &mut self,
        id: i64,
        status: FindingStatus,
        decided_at: Timestamp,
        snoozed_until: Option<Timestamp>,
    ) -> Result<bool, RepoError>;

    fn status_counts(&self) -> Result<Vec<(FindingStatus, u32)>, RepoError>;
}

/// Where the user's expectations are kept. Permanent.
pub trait ExpectationRepository {
    /// Oldest first.
    fn expectations(&self) -> Result<Vec<Expectation>, RepoError>;

    /// Adds the expectation, or (when this kind and subject are already expected) updates its note and ceiling. Returns its id.
    fn add_expectation(&mut self, expectation: &NewExpectation, at: Timestamp) -> Result<i64, RepoError>;

    /// `false` when there was no such expectation.
    fn remove_expectation(&mut self, id: i64) -> Result<bool, RepoError>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectionState {
    /// When detection was first switched on. "New" rules only look at things first seen after this.
    pub switched_on_at: Timestamp,
    pub last_run_at: Option<Timestamp>,
    /// What went wrong in the last run, in plain words.
    pub last_error: Option<String>,
    /// When the first-day baseline ends; `None` for an install that was switched on long before there was one.
    pub baseline_until: Option<Timestamp>,
    /// What the last complete run held back.
    pub held: HeldCounts,
}

impl DetectionState {
    /// From when something merely unusual counts as new: the end of the first-day baseline, else the switch-on.
    pub fn settled_at(&self) -> Timestamp {
        self.baseline_until.map_or(self.switched_on_at, |until| until.max(self.switched_on_at))
    }
}

/// How long after the first switch-on everything merely unusual is taken as what this machine normally has.
pub const FIRST_DAY_MICROS: i64 = 86_400 * 1_000_000;

pub trait DetectionStateRepository {
    fn detection_state(&self) -> Result<Option<DetectionState>, RepoError>;

    /// Records that detection is on and returns when it was FIRST switched on (an earlier call wins). The first switch-on also
    /// starts the first-day baseline (`FIRST_DAY_MICROS`).
    fn switch_on(&mut self, now: Timestamp) -> Result<Timestamp, RepoError>;

    fn record_run(&mut self, at: Timestamp, error: Option<&str>) -> Result<(), RepoError>;

    /// Records what the last complete run held back. Does nothing before detection was switched on.
    fn record_held(&mut self, held: HeldCounts) -> Result<(), RepoError>;
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct DetectError(pub String);

/// One rule (or group of rules). It owns its own read ports; the run only asks it what it found.
pub trait Detector {
    fn name(&self) -> &'static str;

    /// `since` is when detection was first switched on; "new" rules count only what was first seen after it.
    fn detect(&self, since: Timestamp, now: Timestamp) -> Result<Vec<Candidate>, DetectError>;

    /// The ids among `open` (open findings the user never decided about) of those this detector raised that no longer say
    /// something true, so the run closes them. Most rules report an event that stays true: none.
    fn ended(&self, _open: &[Finding], _since: Timestamp) -> Result<Vec<i64>, DetectError> {
        Ok(Vec::new())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RunReport {
    pub candidates: u32,
    pub inserted: u32,
    pub touched: u32,
    pub reopened: u32,
    pub suppressed: u32,
    pub overflow: u32,
    /// Open findings closed because what they are about is now held back, or no longer true.
    pub resolved: u32,
    pub held: HeldCounts,
    /// Detectors that failed, with why. A failed detector never stops the others.
    pub failed: Vec<(String, String)>,
}

/// A subject or dedupe key as it is stored.
pub(crate) fn clean_key(key: &str) -> Option<String> {
    clean_text(key, MAX_KEY_CHARS)
}

/// A candidate with every text cleaned and capped; `None` when it has nothing to show or no usable key.
pub fn clean_candidate(candidate: Candidate) -> Option<Candidate> {
    let title = clean_text(&candidate.title, MAX_TITLE_CHARS)?;
    let why = clean_text(&candidate.why, MAX_TEXT_CHARS)?;
    let subject = clean_key(&candidate.subject)?;
    let dedupe_key = clean_key(&candidate.dedupe_key)?;
    let subject_label = clean_text(&candidate.subject_label, MAX_TITLE_CHARS).unwrap_or_else(|| subject.clone());
    let evidence = candidate
        .evidence
        .iter()
        .filter_map(|line| clean_text(line, MAX_TEXT_CHARS))
        .take(MAX_EVIDENCE_LINES)
        .collect();
    Some(Candidate { title, why, subject, dedupe_key, subject_label, evidence, ..candidate })
}

fn count(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

/// Adds a `Resolve` for every open, undecided finding a detector says has ended, unless this run already writes it (what was
/// found again stays open). A detector that already failed is not asked.
fn close_ended<R: FindingRepository>(
    detectors: &[&dyn Detector],
    repo: &R,
    since: Timestamp,
    now: Timestamp,
    writes: &mut Vec<FindingWrite>,
    report: &mut RunReport,
) -> Result<(), RepoError> {
    let mut open = repo.findings(Some(FindingStatus::Open), MAX_OPEN_CHECKED)?;
    open.retain(|finding| finding.decided_at.is_none());
    let mut written: HashSet<i64> = writes
        .iter()
        .filter_map(|write| match write {
            FindingWrite::Insert(_) => None,
            FindingWrite::Touch { id, .. } | FindingWrite::Reopen { id, .. } | FindingWrite::Resolve { id, .. } => {
                Some(*id)
            }
        })
        .collect();
    for detector in detectors {
        if report.failed.iter().any(|(name, _)| name == detector.name()) {
            continue;
        }
        match detector.ended(&open, since) {
            Ok(ids) => {
                writes.extend(
                    ids.into_iter().filter(|id| written.insert(*id)).map(|id| FindingWrite::Resolve { id, at: now }),
                );
            }
            Err(error) => report.failed.push((detector.name().to_owned(), error.0)),
        }
    }
    Ok(())
}

/// Runs every detector once and stores what they found. The first run switches detection on (the moment "new" counts from).
pub fn run_detection<R>(
    detectors: &[&dyn Detector],
    repo: &mut R,
    now: Timestamp,
    settings: &ReconcileSettings,
) -> Result<RunReport, RepoError>
where
    R: FindingRepository + ExpectationRepository + DetectionStateRepository,
{
    let since = repo.switch_on(now)?;
    let mut report = RunReport::default();
    let mut candidates = Vec::new();
    for detector in detectors {
        match detector.detect(since, now) {
            Ok(found) => candidates.extend(found.into_iter().filter_map(clean_candidate)),
            Err(error) => report.failed.push((detector.name().to_owned(), error.0)),
        }
    }
    report.candidates = count(candidates.len());

    let keys: Vec<String> = candidates.iter().map(|candidate| candidate.dedupe_key.clone()).collect();
    let existing = repo.findings_for_keys(&keys)?;
    let expectations = repo.expectations()?;
    let mut reconciled = reconcile(candidates, &existing, &expectations, now, settings);
    close_ended(detectors, repo, since, now, &mut reconciled.writes, &mut report)?;

    for write in &reconciled.writes {
        match write {
            FindingWrite::Insert(_) => report.inserted += 1,
            FindingWrite::Touch { .. } => report.touched += 1,
            FindingWrite::Reopen { .. } => report.reopened += 1,
            FindingWrite::Resolve { .. } => report.resolved += 1,
        }
    }
    report.suppressed = reconciled.suppressed;
    report.overflow = reconciled.overflow;
    report.held = reconciled.held;
    repo.apply_writes(&reconciled.writes)?;
    // A detector that failed leaves the counts incomplete: the earlier ones are kept.
    if report.failed.is_empty() {
        repo.record_held(reconciled.held)?;
    }

    let error = if report.failed.is_empty() {
        None
    } else {
        Some(report.failed.iter().map(|(name, why)| format!("{name}: {why}")).collect::<Vec<_>>().join("; "))
    };
    repo.record_run(now, error.as_deref())?;
    Ok(report)
}
