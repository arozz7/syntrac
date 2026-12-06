//! The Activity page: who is busy right now and over the chosen range, per metric. Only the top few programs of each metric, taken from
//! the same questions the Overview asks (the CPU, memory and GPU breakdowns, the traffic per program), once for the last minute and once
//! for the range. Nothing here is stored: it is read from the samples and flows the collector already records.

use serde::Serialize;
use syntrac_core::{FlowQueries, MetricsRepository, ProcessInstanceId, ProcessRepository, RepoError, Timestamp};

use crate::names::display_name;
use crate::views::{clamp_range_secs, id_text, image_path_of, ms, range_start};

/// "Right now" is the last minute: long enough to hold several samples, short enough not to be an average of the afternoon.
pub const NOW_WINDOW_SECS: u64 = 60;
/// How many programs each list shows.
pub const TOP_ACTIVITY: usize = 3;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityEntryView {
    pub instance: Option<String>,
    pub pid: u32,
    pub name: String,
    pub image_path: Option<String>,
    /// CPU and GPU: a percentage (the whole machine; the program's busiest GPU engine). Memory and network: bytes (the memory held on
    /// average; bytes sent plus received).
    pub value: f64,
    /// The highest value in the window, for the metrics that have one (not the network).
    pub peak: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityWindowView {
    /// `false` when nothing was recorded for this metric in the window (no samples; for the GPU, no counters): never shown as "idle".
    pub recorded: bool,
    /// Busiest first, at most [`TOP_ACTIVITY`], only programs with something to report.
    pub entries: Vec<ActivityEntryView>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityMetricView {
    /// `cpu`, `memory`, `gpu` or `network`.
    pub id: String,
    pub now: ActivityWindowView,
    pub range: ActivityWindowView,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityView {
    pub from_ms: i64,
    pub to_ms: i64,
    pub now_from_ms: i64,
    pub now_window_secs: u64,
    pub metrics: Vec<ActivityMetricView>,
}

struct Windows {
    cpu: ActivityWindowView,
    memory: ActivityWindowView,
    gpu: ActivityWindowView,
    network: ActivityWindowView,
}

/// The top programs of every metric for the last `range_secs` seconds, and for the last minute.
pub fn activity<R>(repo: &R, now: Timestamp, range_secs: u64) -> Result<ActivityView, RepoError>
where
    R: MetricsRepository + FlowQueries + ProcessRepository,
{
    let range_from = range_start(now, clamp_range_secs(range_secs));
    let now_from = range_start(now, NOW_WINDOW_SECS);
    let in_the_last_minute = windows(repo, now_from, now)?;
    let in_the_range = windows(repo, range_from, now)?;
    let metric = |id: &str, now: ActivityWindowView, range: ActivityWindowView| ActivityMetricView {
        id: id.to_owned(),
        now,
        range,
    };
    Ok(ActivityView {
        from_ms: ms(range_from),
        to_ms: ms(now),
        now_from_ms: ms(now_from),
        now_window_secs: NOW_WINDOW_SECS,
        metrics: vec![
            metric("cpu", in_the_last_minute.cpu, in_the_range.cpu),
            metric("memory", in_the_last_minute.memory, in_the_range.memory),
            metric("gpu", in_the_last_minute.gpu, in_the_range.gpu),
            metric("network", in_the_last_minute.network, in_the_range.network),
        ],
    })
}

fn windows<R>(repo: &R, from: Timestamp, to: Timestamp) -> Result<Windows, RepoError>
where
    R: MetricsRepository + FlowQueries + ProcessRepository,
{
    let cpu = repo.cpu_breakdown(from, to, TOP_ACTIVITY)?;
    let memory = repo.memory_breakdown(from, to, TOP_ACTIVITY)?;
    let gpu = repo.gpu_breakdown(from, to, TOP_ACTIVITY)?;
    let traffic = repo.top_programs_by_traffic(from, to, TOP_ACTIVITY)?;

    let mut cpu_entries = Vec::new();
    for p in &cpu.processes {
        cpu_entries.push(entry(
            repo,
            p.instance,
            p.pid,
            f64::from(p.avg_cpu_percent),
            Some(f64::from(p.peak_cpu_percent)),
        )?);
    }
    let mut memory_entries = Vec::new();
    for p in &memory.processes {
        memory_entries.push(entry(repo, p.instance, p.pid, p.avg_bytes as f64, Some(p.peak_bytes as f64))?);
    }
    let mut gpu_entries = Vec::new();
    for p in &gpu.processes {
        gpu_entries.push(entry(repo, p.instance, p.pid, f64::from(p.avg_percent), Some(f64::from(p.peak_percent)))?);
    }
    let mut network_entries = Vec::new();
    for p in &traffic {
        network_entries.push(entry(repo, p.process, p.pid, (p.bytes_sent + p.bytes_received) as f64, None)?);
    }

    Ok(Windows {
        cpu: window(cpu.window_samples > 0, cpu_entries),
        memory: window(memory.window_samples > 0, memory_entries),
        gpu: window(gpu.reading_samples > 0, gpu_entries),
        // No traffic is a real answer for the network (nothing was sent), unlike a metric that was never sampled.
        network: window(true, network_entries),
    })
}

/// A list without the programs that had nothing to report (a listed program can have used no CPU at all).
fn window(recorded: bool, mut entries: Vec<ActivityEntryView>) -> ActivityWindowView {
    entries.retain(|e| e.value > 0.0);
    ActivityWindowView { recorded, entries }
}

fn entry<R: ProcessRepository>(
    repo: &R,
    instance: Option<ProcessInstanceId>,
    pid: u32,
    value: f64,
    peak: Option<f64>,
) -> Result<ActivityEntryView, RepoError> {
    let image_path = image_path_of(repo, instance)?;
    Ok(ActivityEntryView {
        instance: instance.map(id_text),
        pid,
        name: display_name(image_path.as_deref().unwrap_or_default(), pid),
        image_path,
        value,
        peak,
    })
}
