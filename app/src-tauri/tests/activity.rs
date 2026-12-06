//! The Activity page: the top programs per metric, over the last minute and over the chosen range, built from the repository traits.

use std::net::Ipv4Addr;

use syntrac_app_lib::activity::{activity, ActivityMetricView, ActivityView, NOW_WINDOW_SECS};
use syntrac_core::{EventRepository, MetricsRepository, ProcessInstanceId, ProcessRepository, Timestamp};
use syntrac_testkit::fixtures::{
    at_secs, gpu_process_metric, memory_process_metric, metrics_sample, net_flow, process_metric, running_process,
    with_gpu_reading, with_memory, EventFactory, BEACON_TARGET,
};
use syntrac_testkit::InMemoryRepository;

fn now() -> Timestamp {
    at_secs(10_000)
}

fn named(pid: u32, path: &str) -> syntrac_core::ProcessRecord {
    let mut record = running_process(pid, at_secs(100));
    record.image_path = path.into();
    record
}

fn metric<'a>(view: &'a ActivityView, id: &str) -> &'a ActivityMetricView {
    view.metrics.iter().find(|m| m.id == id).unwrap_or_else(|| panic!("no metric {id}"))
}

fn names(entries: &[syntrac_app_lib::activity::ActivityEntryView]) -> Vec<&str> {
    entries.iter().map(|e| e.name.as_str()).collect()
}

/// Four programs. An hour ago A was busy; in the last minute B is. Range: the last hour.
fn repo_with_programs() -> (InMemoryRepository, [ProcessInstanceId; 4]) {
    let mut repo = InMemoryRepository::default();
    let paths = [r"C:\apps\a.exe", r"C:\apps\b.exe", r"C:\apps\c.exe", r"C:\apps\d.exe"];
    let mut ids = Vec::new();
    for (index, path) in paths.iter().enumerate() {
        let record = named(index as u32 + 1, path);
        ids.push(record.id);
        repo.record_start(record).unwrap();
    }
    let [a, b, c, d] = [ids[0], ids[1], ids[2], ids[3]];
    // t=9 000 (inside the range, outside the last minute): A 40%, C 5%, D 1%.
    repo.append_metrics(&metrics_sample(
        9_000,
        50.0,
        vec![process_metric(1, Some(a), 40.0), process_metric(3, Some(c), 5.0), process_metric(4, Some(d), 1.0)],
        0.0,
        0,
    ))
    .unwrap();
    // t=9 990 (inside the last minute): B 30%, A 2%, C 1%.
    repo.append_metrics(&metrics_sample(
        9_990,
        35.0,
        vec![process_metric(2, Some(b), 30.0), process_metric(1, Some(a), 2.0), process_metric(3, Some(c), 1.0)],
        0.0,
        0,
    ))
    .unwrap();
    (repo, [a, b, c, d])
}

#[test]
fn the_last_minute_and_the_range_can_name_different_programs_and_each_figure_is_an_average() {
    let (repo, _) = repo_with_programs();

    let view = activity(&repo, now(), 3600).unwrap();

    let cpu = metric(&view, "cpu");
    // Last minute: one sample, B 30 and A 2. Range: two samples, A (40+2)/2 = 21, B 30/2 = 15.
    assert_eq!(names(&cpu.now.entries), ["b.exe", "a.exe", "c.exe"]);
    assert!((cpu.now.entries[0].value - 30.0).abs() < 1e-3);
    assert_eq!(names(&cpu.range.entries), ["a.exe", "b.exe", "c.exe"]);
    assert!((cpu.range.entries[0].value - 21.0).abs() < 1e-3);
    assert!((cpu.range.entries[0].peak.unwrap() - 40.0).abs() < 1e-3);
}

#[test]
fn only_the_top_three_are_listed() {
    let (repo, _) = repo_with_programs();

    let view = activity(&repo, now(), 3600).unwrap();

    assert_eq!(metric(&view, "cpu").range.entries.len(), 3, "D is the fourth in the range");
}

#[test]
fn the_window_lengths_and_times_are_reported() {
    let (repo, _) = repo_with_programs();

    let view = activity(&repo, now(), 3600).unwrap();

    assert_eq!(view.now_window_secs, NOW_WINDOW_SECS);
    assert_eq!(view.to_ms, 10_000_000);
    assert_eq!(view.now_from_ms, 10_000_000 - NOW_WINDOW_SECS as i64 * 1000);
    assert_eq!(view.from_ms, 10_000_000 - 3_600_000);
}

#[test]
fn memory_is_in_bytes_with_the_peak_and_the_names_of_the_holders() {
    let mut repo = InMemoryRepository::default();
    let big = named(1, r"C:\apps\big.exe");
    repo.record_start(big.clone()).unwrap();
    for (at, held) in [(9_000, 2_000), (9_990, 6_000)] {
        repo.append_metrics(&with_memory(
            metrics_sample(at, 5.0, vec![memory_process_metric(1, Some(big.id), held)], 0.0, 0),
            8_000,
            16_000,
            0,
        ))
        .unwrap();
    }

    let view = activity(&repo, now(), 3600).unwrap();

    let memory = metric(&view, "memory");
    assert_eq!(names(&memory.now.entries), ["big.exe"]);
    assert_eq!(memory.now.entries[0].value, 6_000.0);
    assert_eq!((memory.range.entries[0].value, memory.range.entries[0].peak), (4_000.0, Some(6_000.0)));
}

#[test]
fn the_gpu_says_it_was_not_recorded_rather_than_listing_nothing_as_idle() {
    let (repo, _) = repo_with_programs();

    let view = activity(&repo, now(), 3600).unwrap();

    let gpu = metric(&view, "gpu");
    assert!(!gpu.now.recorded && !gpu.range.recorded, "the samples have no GPU reading");
    assert!(gpu.range.entries.is_empty());
}

#[test]
fn the_gpu_lists_only_programs_that_used_it_when_it_was_recorded() {
    let mut repo = InMemoryRepository::default();
    let renderer = named(1, r"C:\apps\render.exe");
    let idle = named(2, r"C:\apps\idle.exe");
    repo.record_start(renderer.clone()).unwrap();
    repo.record_start(idle.clone()).unwrap();
    repo.append_metrics(&with_gpu_reading(
        metrics_sample(
            9_990,
            5.0,
            vec![
                gpu_process_metric(1, Some(renderer.id), 1.0, 60.0, 1_000),
                gpu_process_metric(2, Some(idle.id), 1.0, 0.0, 0),
            ],
            0.0,
            0,
        ),
        Some(70.0),
    ))
    .unwrap();

    let view = activity(&repo, now(), 3600).unwrap();

    let gpu = metric(&view, "gpu");
    assert!(gpu.now.recorded);
    assert_eq!(names(&gpu.now.entries), ["render.exe"]);
    assert!((gpu.now.entries[0].value - 60.0).abs() < 1e-3);
}

#[test]
fn network_ranks_programs_by_total_bytes_in_each_window_and_ignores_this_machine() {
    let mut repo = InMemoryRepository::default();
    let uploader = named(1, r"C:\apps\upload.exe");
    let browser = named(2, r"C:\apps\browser.exe");
    repo.record_start(uploader.clone()).unwrap();
    repo.record_start(browser.clone()).unwrap();
    let mut f = EventFactory::default();
    let mut flow = |at: i64, owner: &syntrac_core::ProcessRecord, remote: Ipv4Addr, sent: u64, received: u64| {
        let mut event = f.make(at_secs(at), net_flow(owner.pid, remote, sent, received, at));
        event.process_instance_id = Some(owner.id);
        event
    };
    repo.append(&[
        flow(9_000, &uploader, BEACON_TARGET, 5_000, 0), // an hour-range flow, not in the last minute
        flow(9_990, &browser, BEACON_TARGET, 100, 900),
        flow(9_991, &uploader, Ipv4Addr::LOCALHOST, 50_000, 50_000), // this machine itself: not counted
    ])
    .unwrap();

    let view = activity(&repo, now(), 3600).unwrap();

    let network = metric(&view, "network");
    assert_eq!(names(&network.now.entries), ["browser.exe"]);
    assert_eq!(network.now.entries[0].value, 1_000.0);
    assert_eq!(names(&network.range.entries), ["upload.exe", "browser.exe"]);
    assert_eq!(network.range.entries[0].value, 5_000.0);
}

#[test]
fn an_empty_store_gives_empty_lists_and_no_recorded_metrics_except_the_network() {
    let repo = InMemoryRepository::default();

    let view = activity(&repo, now(), 3600).unwrap();

    for id in ["cpu", "memory", "gpu"] {
        let metric = metric(&view, id);
        assert!(!metric.now.recorded && !metric.range.recorded, "{id}: nothing was sampled");
        assert!(metric.now.entries.is_empty() && metric.range.entries.is_empty());
    }
    assert!(metric(&view, "network").range.recorded, "no flows is a real answer for the network: nothing was sent");
}
