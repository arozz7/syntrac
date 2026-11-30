//! What keeps a new install quiet without hiding anything that deserves a look (docs/ALERTS-PLAN.md, slice Q): Microsoft's own
//! programs judged by evidence, the wait for a program's file to be read, the first-day baseline and per-user service names.
//! All pure.

use syntrac_core::findings::{
    reconcile, Candidate, Finding, FindingStatus, FindingWrite, HeldBack, ReconcileSettings, Tier,
};
use syntrac_core::identity_run::is_due;
use syntrac_core::new_things::{new_thing_candidates, NewThingsFacts, MAX_NEW_PER_RULE};
use syntrac_core::start_entry_end::ended_start_entries;
use syntrac_core::{
    is_session_of, session_base_name, AccountKind, AccountSeen, Executable, ExecutableContext, FileFacts,
    IdentityEntry, IdentityFailure, IdentityRecord, IdentitySettings, InspectErrorKind, LauncherKind, LauncherSeen,
    LedgerEntry, Signature, SignatureStatus, Timestamp,
};

const HOUR: i64 = 3_600 * 1_000_000;

fn at(hour: i64) -> Timestamp {
    Timestamp::from_micros(hour * HOUR)
}

/// Detection was switched on at hour 1000; the first day ends at hour 1024.
const ON: i64 = 1000;
const SETTLED: i64 = 1024;
const NOW: i64 = 1100;

const WINDOWS_TOOL: &str = r"C:\Windows\System32\curl.exe";
const VENDOR: &str = r"C:\Program Files\Vendor\app\tool.exe";
const DOWNLOADS: &str = r"C:\Users\someone\Downloads\setup.exe";

fn signed(signer: &str, microsoft_root: Option<bool>) -> FileFacts {
    FileFacts {
        signature: Signature {
            status: SignatureStatus::Valid,
            signer: Some(signer.to_owned()),
            microsoft_root,
            ..Signature::default()
        },
        ..FileFacts::default()
    }
}

fn windows() -> FileFacts {
    signed("Microsoft Windows", Some(true))
}

fn unsigned() -> FileFacts {
    FileFacts::default()
}

fn entry(path: &str, first_seen: i64, facts: Option<FileFacts>) -> IdentityEntry {
    let exe = Executable::from_path(path).unwrap();
    IdentityEntry {
        exe: exe.clone(),
        seen: Some(LedgerEntry { first_seen: at(first_seen), last_seen: at(first_seen + 1) }),
        record: facts.map(|facts| IdentityRecord {
            exe,
            facts: Some(facts),
            inspected_at: Some(at(first_seen)),
            last_attempt: at(first_seen),
            failure: None,
        }),
    }
}

fn start_entry(location: &str, first_seen: i64) -> LauncherSeen {
    LauncherSeen {
        kind: LauncherKind::RunKey,
        location: location.into(),
        detail: String::new(),
        arguments: String::new(),
        first_seen: at(first_seen),
        last_seen: at(NOW),
        current: true,
    }
}

fn account(sid: &str, kind: AccountKind, first_seen: i64) -> AccountSeen {
    AccountSeen { sid: sid.into(), name: Some(sid.into()), kind, first_seen: at(first_seen), last_seen: at(NOW) }
}

#[derive(Default)]
struct World {
    entries: Vec<IdentityEntry>,
    launchers: Vec<(Executable, Vec<LauncherSeen>)>,
    contexts: Vec<(Executable, ExecutableContext)>,
}

impl World {
    fn of(entries: Vec<IdentityEntry>) -> Self {
        Self { entries, ..Self::default() }
    }

    fn facts(&self, now: i64) -> NewThingsFacts<'_> {
        NewThingsFacts {
            since: at(ON),
            settled: at(SETTLED),
            now: at(now),
            system_drive: "c:",
            known: &[],
            entries: &self.entries,
            launchers: &self.launchers,
            contexts: &self.contexts,
            changes: &[],
        }
    }

    fn run_at(&self, now: i64) -> Vec<Candidate> {
        new_thing_candidates(&self.facts(now))
    }

    fn ended(&self, open: &[Finding]) -> Vec<i64> {
        ended_start_entries(&self.facts(NOW), open)
    }

    fn run(&self) -> Vec<Candidate> {
        self.run_at(NOW)
    }

    fn held(&self) -> Vec<Option<HeldBack>> {
        self.run().into_iter().map(|c| c.held).collect()
    }
}

// ---- Microsoft's own programs

#[test]
fn a_microsoft_signed_program_in_a_protected_folder_is_held_back() {
    for path in [
        WINDOWS_TOOL,
        r"C:\Windows\explorer.exe",
        r"C:\Program Files\WindowsApps\Microsoft.Terminal_1.0_x64__abc\WindowsTerminal.exe",
    ] {
        let world = World::of(vec![entry(path, NOW - 5, Some(windows()))]);

        assert_eq!(world.held(), vec![Some(HeldBack::WindowsComponent)], "{path}");
    }
}

#[test]
fn every_microsoft_signer_windows_ships_with_counts_and_the_driver_publisher_does_not() {
    for signer in [
        "Microsoft Windows",
        "Microsoft Windows Publisher",
        "Microsoft Corporation",
        "Microsoft 3rd Party Application Component",
        "Microsoft Windows Third Party Application Component",
        "Microsoft Dynamic Code Publisher",
    ] {
        let world = World::of(vec![entry(WINDOWS_TOOL, NOW - 5, Some(signed(signer, Some(true))))]);
        assert_eq!(world.held(), vec![Some(HeldBack::WindowsComponent)], "{signer}");
    }
    for signer in ["Microsoft Windows Hardware Compatibility Publisher", "Microsoft Windows Impostor", "HP Inc."] {
        let world = World::of(vec![entry(WINDOWS_TOOL, NOW - 5, Some(signed(signer, Some(true))))]);
        assert_eq!(world.held(), vec![None], "{signer}");
    }
}

#[test]
fn the_name_alone_is_not_enough_the_chain_the_signature_and_the_folder_all_have_to_agree() {
    // The same words in a certificate that does not lead to a Microsoft root.
    let impostor = World::of(vec![entry(WINDOWS_TOOL, NOW - 5, Some(signed("Microsoft Windows", Some(false))))]);
    // A genuine signature in a folder ordinary programs can write to.
    let dropped = World::of(vec![entry(DOWNLOADS, NOW - 5, Some(windows()))]);
    let temp = World::of(vec![entry(r"C:\Windows\Temp\x.exe", NOW - 5, Some(windows()))]);
    let other_drive = World::of(vec![entry(r"D:\Windows\System32\x.exe", NOW - 5, Some(windows()))]);
    // Signed words without a valid signature.
    let mut broken = windows();
    broken.signature.status = SignatureStatus::Untrusted;
    let untrusted = World::of(vec![entry(WINDOWS_TOOL, NOW - 5, Some(broken))]);

    for world in [impostor, dropped, temp, other_drive, untrusted] {
        assert_eq!(world.held(), vec![None]);
    }
}

#[test]
fn a_start_entry_for_a_windows_program_is_still_raised() {
    let mut world = World::of(vec![entry(WINDOWS_TOOL, ON - 10, Some(windows()))]);
    world.launchers = vec![(world.entries[0].exe.clone(), vec![start_entry(r"HKCU\Run\x", NOW - 5)])];

    let found = world.run();

    assert_eq!(found.len(), 1);
    assert_eq!((found[0].kind.as_str(), found[0].held), ("new_start_entry", None));
}

// ---- waiting for the file to be read

#[test]
fn a_new_program_is_not_judged_before_its_file_has_been_read_but_not_for_ever() {
    let world = World::of(vec![entry(VENDOR, NOW, None)]);

    assert!(world.run_at(NOW).is_empty(), "just seen: wait");
    let later = world.run_at(NOW + 2);
    assert_eq!(later.len(), 1, "still unread after the wait: say so");
    assert!(later[0].evidence.iter().any(|line| line.contains("not been read")));
}

#[test]
fn a_file_that_could_not_be_read_is_raised_at_once() {
    let mut failed = entry(VENDOR, NOW, None);
    failed.record = Some(IdentityRecord {
        exe: failed.exe.clone(),
        facts: None,
        inspected_at: None,
        last_attempt: at(NOW),
        failure: Some(IdentityFailure { kind: InspectErrorKind::NotFound, message: "gone".into(), attempts: 1 }),
    });

    assert_eq!(World::of(vec![failed]).run().len(), 1);
}

#[test]
fn a_microsoft_signature_whose_chain_is_not_checked_yet_waits_too() {
    let world = World::of(vec![entry(WINDOWS_TOOL, NOW, Some(signed("Microsoft Windows", None)))]);

    assert!(world.run_at(NOW).is_empty());
    assert_eq!(world.run_at(NOW + 2).len(), 1, "never silently trusted without the check");
}

// ---- the first day

#[test]
fn an_unusual_new_program_of_the_first_day_is_held_back_and_a_later_one_is_raised() {
    let world = World::of(vec![
        entry(VENDOR, ON + 5, Some(signed("Vendor", Some(false)))),
        entry(r"C:\Program Files\Later\later.exe", SETTLED + 5, Some(signed("Later", Some(false)))),
    ]);

    let found = world.run();

    assert_eq!(
        found.iter().map(|c| (c.subject_label.as_str(), c.held)).collect::<Vec<_>>(),
        vec![("later.exe", None), ("tool.exe", Some(HeldBack::FirstDay))],
        "what is raised comes first, what is held back after it"
    );
}

#[test]
fn a_suspicious_program_of_the_first_day_is_raised_at_once() {
    let world = World::of(vec![entry(DOWNLOADS, ON + 5, Some(unsigned()))]);

    let found = world.run_at(ON + 6);

    assert_eq!(found.len(), 1);
    assert_eq!((found[0].tier, found[0].held), (Tier::Suspicious, None));
}

#[test]
fn a_later_version_of_a_first_day_product_is_an_update_not_news() {
    let world = World::of(vec![
        entry(r"C:\Program Files\Vendor\1.0\tool.exe", ON + 5, Some(signed("Vendor", Some(false)))),
        entry(r"C:\Program Files\Vendor\2.0\tool.exe", SETTLED + 5, Some(signed("Vendor", Some(false)))),
    ]);

    assert_eq!(world.held(), vec![Some(HeldBack::FirstDay), Some(HeldBack::Update)]);
}

#[test]
fn a_start_entry_added_after_the_first_day_to_a_first_day_program_is_raised() {
    let mut world = World::of(vec![entry(VENDOR, ON + 5, Some(signed("Vendor", Some(false))))]);
    world.launchers =
        vec![(world.entries[0].exe.clone(), vec![start_entry("early", ON + 6), start_entry("late", SETTLED + 5)])];

    let starts: Vec<(String, Option<HeldBack>)> = world
        .run()
        .into_iter()
        .filter(|c| c.kind == "new_start_entry")
        .map(|c| (c.subject.rsplit('|').next().unwrap_or_default().to_owned(), c.held))
        .collect();

    assert_eq!(starts, vec![("late".to_owned(), None), ("early".to_owned(), Some(HeldBack::FirstDay))]);
}

#[test]
fn a_suspicious_first_day_program_has_one_finding_that_also_says_how_it_starts() {
    let mut world = World::of(vec![entry(DOWNLOADS, ON + 5, Some(unsigned()))]);
    world.launchers = vec![(world.entries[0].exe.clone(), vec![start_entry("early", ON + 6)])];

    let found = world.run();

    assert_eq!(found.iter().map(|c| c.kind.as_str()).collect::<Vec<_>>(), vec!["new_program"]);
}

#[test]
fn a_new_account_on_the_first_day_is_held_back_unless_it_is_suspicious() {
    for (facts, held) in [(signed("Vendor", Some(false)), Some(HeldBack::FirstDay)), (unsigned(), None)] {
        let mut world = World::of(vec![entry(VENDOR, ON - 10, Some(facts))]);
        world.contexts = vec![(
            world.entries[0].exe.clone(),
            ExecutableContext {
                accounts: vec![
                    account("user", AccountKind::User, ON - 5),
                    account("system", AccountKind::System, ON + 5),
                ],
                ..ExecutableContext::default()
            },
        )];

        let found = world.run();

        assert_eq!(found.iter().map(|c| c.held).collect::<Vec<_>>(), vec![held]);
    }
}

#[test]
fn the_cap_of_a_rule_limits_what_is_raised_and_never_what_is_counted_as_held() {
    let many = MAX_NEW_PER_RULE + 20;
    let entries =
        (0..many)
            .map(|n| entry(&format!(r"C:\Program Files\P{n}\a.exe"), ON + 5, Some(signed("Vendor", Some(false)))))
            .chain((0..many).map(|n| {
                entry(&format!(r"C:\Program Files\Q{n}\a.exe"), SETTLED + 5, Some(signed("Other", Some(false))))
            }))
            .collect();

    let found = World::of(entries).run();

    assert_eq!(found.iter().filter(|c| c.held.is_some()).count(), many);
    assert_eq!(found.iter().filter(|c| c.held.is_none()).count(), MAX_NEW_PER_RULE);
}

// ---- reconciling what is held back

fn stored(id: i64, key: &str, status: FindingStatus) -> Finding {
    Finding {
        id,
        kind: "new_program".into(),
        subject: key.into(),
        subject_label: key.into(),
        tier: Tier::Unusual,
        title: key.into(),
        why: "why".into(),
        evidence: Vec::new(),
        dedupe_key: key.into(),
        level: None,
        status,
        first_at: at(ON),
        last_at: at(ON),
        hits: 1,
        decided_at: None,
        snoozed_until: None,
    }
}

fn held(key: &str) -> Candidate {
    Candidate {
        kind: "new_program".into(),
        subject: key.into(),
        subject_label: key.into(),
        tier: Tier::Unusual,
        title: key.into(),
        why: "why".into(),
        evidence: Vec::new(),
        dedupe_key: key.into(),
        level: None,
        at: at(NOW),
        held: Some(HeldBack::WindowsComponent),
    }
}

#[test]
fn a_held_candidate_is_never_inserted_it_closes_an_open_finding_and_leaves_the_users_decisions_alone() {
    let existing = [
        stored(1, "open", FindingStatus::Open),
        stored(2, "concern", FindingStatus::NotExpected),
        stored(3, "snoozed", FindingStatus::Snoozed),
        stored(4, "done", FindingStatus::Resolved),
    ];
    let candidates = ["open", "concern", "snoozed", "done", "never"].map(held).to_vec();

    let result = reconcile(candidates, &existing, &[], at(NOW), &ReconcileSettings { max_new: 10 });

    assert_eq!(result.writes, vec![FindingWrite::Resolve { id: 1, at: at(NOW) }]);
    assert_eq!((result.held.windows, result.held.first_day, result.overflow), (5, 0, 0));
}

// ---- per-user services

#[test]
fn the_logon_session_suffix_of_a_per_user_service_is_removed() {
    assert_eq!(session_base_name("CDPUserSvc_5dec4"), Some("CDPUserSvc"));
    assert_eq!(session_base_name("OneSyncSvc_80259"), Some("OneSyncSvc"));
    assert_eq!(session_base_name("A_B_1f"), Some("A_B"));
    for name in ["CDPUserSvc", "my_service", "_5dec4", "Svc_", "Svc_xyz12", "Svc_0123456789abcdef0"] {
        assert_eq!(session_base_name(name), None, "{name}");
    }
}

#[test]
fn a_name_is_a_session_of_a_base_only_when_it_is_that_base_and_a_suffix() {
    assert!(is_session_of("cdpusersvc_80259", "CDPUserSvc"));
    assert!(!is_session_of("CDPUserSvc", "CDPUserSvc"));
    assert!(!is_session_of("CDPUserSvcX_80259", "CDPUserSvc"));
    assert!(!is_session_of("CDPUserSvc_extra_80259", "CDPUserSvc"));
}

// ---- reading old files again

#[test]
fn a_microsoft_reading_from_before_the_root_was_recorded_is_due_again_at_once() {
    let now = at(NOW);
    let just_read = |facts| entry(WINDOWS_TOOL, NOW, Some(facts));
    let settings = IdentitySettings::default();

    assert!(is_due(&just_read(signed("Microsoft Windows", None)), now, &settings));
    assert!(!is_due(&just_read(signed("Microsoft Windows", Some(false))), now, &settings), "checked: not again");
    assert!(!is_due(&just_read(signed("HP Inc.", None)), now, &settings), "only matters for a Microsoft signature");
}

// ---- updates

#[test]
fn an_update_is_held_back_quietly_so_a_finding_raised_before_its_file_was_read_can_close() {
    let world = World::of(vec![
        entry(r"C:\Program Files\Vendor\1.0\tool.exe", ON - 10, Some(signed("Vendor", Some(false)))),
        entry(r"C:\Program Files\Vendor\2.0\tool.exe", NOW - 5, Some(signed("Vendor", Some(false)))),
    ]);

    let found = world.run();

    assert_eq!(found.iter().map(|c| c.held).collect::<Vec<_>>(), vec![Some(HeldBack::Update)]);
    let key = found[0].dedupe_key.clone();
    let open = [stored(1, &key, FindingStatus::Open)];
    let result = reconcile(found, &open, &[], at(NOW), &ReconcileSettings { max_new: 10 });
    assert_eq!(result.writes, vec![FindingWrite::Resolve { id: 1, at: at(NOW) }]);
    assert_eq!((result.held.first_day, result.held.windows), (0, 0), "updates are not news, so they are not counted");
}

#[test]
fn a_finding_the_user_reopened_stays_open_even_when_it_would_be_held_back() {
    let mut reopened = stored(1, "mine", FindingStatus::Open);
    reopened.decided_at = Some(at(ON + 1));

    let result = reconcile(vec![held("mine")], &[reopened], &[], at(NOW), &ReconcileSettings { max_new: 10 });

    assert!(result.writes.is_empty());
}

// ---- start entry findings that no longer say something true

const ENTRY: &str = r"HKCU\Run\x";

/// An open finding about the ENTRY of the program at `path`.
fn about_entry(id: i64, path: &str, kind: LauncherKind, tier: Tier) -> Finding {
    let subject = format!("{}|{}|{}", path.to_lowercase(), kind.as_str(), ENTRY.to_lowercase());
    Finding { kind: "new_start_entry".into(), subject, tier, ..stored(id, "start", FindingStatus::Open) }
}

/// A program seen running at `program_seen`, with one start entry first seen at `entry_seen`.
fn with_entry(path: &str, facts: FileFacts, program_seen: i64, kind: LauncherKind, entry_seen: i64) -> World {
    let mut world = World::of(vec![entry(path, program_seen, Some(facts))]);
    let mut seen = start_entry(ENTRY, entry_seen);
    seen.kind = kind;
    world.launchers = vec![(world.entries[0].exe.clone(), vec![seen])];
    world
}

fn vendor() -> FileFacts {
    signed("Vendor", Some(false))
}

#[test]
fn a_finding_about_an_entry_that_was_there_at_switch_on_ends() {
    let world = with_entry(VENDOR, vendor(), ON - 10, LauncherKind::ServiceAuto, ON - 1);

    let ended = world.ended(&[about_entry(7, VENDOR, LauncherKind::ServiceAuto, Tier::Unusual)]);

    assert_eq!(ended, vec![7]);
}

#[test]
fn a_finding_about_an_entry_that_is_gone_ends() {
    let mut world = with_entry(VENDOR, vendor(), ON - 10, LauncherKind::Task, SETTLED + 5);
    let open = [about_entry(7, VENDOR, LauncherKind::Task, Tier::Unusual)];
    assert!(world.ended(&open).is_empty(), "still there, and it is news");

    world.launchers[0].1[0].current = false;

    assert_eq!(world.ended(&open), vec![7]);
}

#[test]
fn a_first_day_entry_ends_even_when_its_program_first_ran_after_the_first_day() {
    // A driver update: the service points at the new file on day one, and the file first runs the day after.
    let world = with_entry(VENDOR, vendor(), SETTLED + 5, LauncherKind::ServiceAuto, ON + 6);

    assert_eq!(world.ended(&[about_entry(7, VENDOR, LauncherKind::ServiceAuto, Tier::Unusual)]), vec![7]);
}

#[test]
fn an_entry_added_after_the_first_day_keeps_its_finding_while_it_is_there() {
    for program_seen in [ON - 10, SETTLED + 6] {
        let world = with_entry(VENDOR, vendor(), program_seen, LauncherKind::Task, SETTLED + 5);

        assert!(world.ended(&[about_entry(7, VENDOR, LauncherKind::Task, Tier::Unusual)]).is_empty());
    }
}

#[test]
fn nothing_suspicious_ends_by_itself() {
    // Raised as suspicious, and the entry is gone: removing itself is no reason to be forgotten.
    let mut gone = with_entry(DOWNLOADS, unsigned(), ON - 10, LauncherKind::Task, SETTLED + 5);
    gone.launchers[0].1[0].current = false;
    assert!(gone.ended(&[about_entry(7, DOWNLOADS, LauncherKind::Task, Tier::Suspicious)]).is_empty());

    // Raised as merely unusual on day one, but the file as read now deserves a look.
    let changed = with_entry(DOWNLOADS, unsigned(), SETTLED + 6, LauncherKind::Task, ON + 6);
    assert!(changed.ended(&[about_entry(7, DOWNLOADS, LauncherKind::Task, Tier::Unusual)]).is_empty());
}

#[test]
fn a_run_once_entry_that_ran_and_went_keeps_its_finding() {
    let mut world = with_entry(VENDOR, vendor(), ON - 10, LauncherKind::RunOnce, SETTLED + 5);
    world.launchers[0].1[0].current = false;

    assert!(world.ended(&[about_entry(7, VENDOR, LauncherKind::RunOnce, Tier::Unusual)]).is_empty());
}

#[test]
fn only_start_entry_findings_about_a_recorded_entry_are_judged() {
    let world = with_entry(VENDOR, vendor(), ON - 10, LauncherKind::Task, ON - 1);
    let other_kind =
        Finding { kind: "new_account".into(), ..about_entry(7, VENDOR, LauncherKind::Task, Tier::Unusual) };
    let unrecorded = about_entry(8, WINDOWS_TOOL, LauncherKind::Task, Tier::Unusual);

    assert!(world.ended(&[other_kind, unrecorded]).is_empty(), "no record of it: nothing is known to have ended");
}
