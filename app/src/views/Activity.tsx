import { useState } from 'react';
import { useApi } from '../api/ApiContext';
import type { ActivityEntryView, ActivityMetricId, ActivityMetricView, ActivityView } from '../api/types';
import { DataGate } from '../components/DataGate';
import { RANGES, RangePicker } from '../components/RangePicker';
import { formatBytes, formatPercent } from '../format';
import { usePolled } from '../hooks/usePolled';

const REFRESH_MS = 5000;
const DEFAULT_RANGE_SECS = 900;

interface MetricInfo {
  title: string;
  /** What the figures are, so a percentage is never read as something it is not. */
  note: string;
  format: (value: number) => string;
  /** Said instead of an empty list when nothing was recorded for the window (never shown as idle). */
  notRecorded: string;
  empty: string;
}

const METRICS: Record<ActivityMetricId, MetricInfo> = {
  cpu: {
    title: 'CPU',
    note: 'Average share of the whole machine.',
    format: formatPercent,
    notRecorded: 'CPU use was not recorded in this window.',
    empty: 'No program used the CPU in this window.',
  },
  memory: {
    title: 'Memory',
    note: 'Average physical memory (RAM) each program held.',
    format: formatBytes,
    notRecorded: 'Memory use was not recorded in this window.',
    empty: 'No program held memory in this window.',
  },
  gpu: {
    title: 'GPU',
    note: "Average share of the program's busiest GPU engine, not of the machine.",
    format: formatPercent,
    notRecorded: 'GPU use was not recorded in this window: the counters were not available.',
    empty: 'No program used the GPU in this window.',
  },
  network: {
    title: 'Network',
    note: 'Bytes sent plus received, not counting traffic to this machine itself.',
    format: formatBytes,
    notRecorded: 'Network activity was not recorded in this window.',
    empty: 'No network activity in this window.',
  },
};

function rangeLabel(secs: number): string {
  return RANGES.find((range) => range.secs === secs)?.label ?? `${secs} s`;
}

function Entries({
  entries,
  recorded,
  scale,
  info,
}: {
  entries: ActivityEntryView[];
  recorded: boolean;
  scale: number;
  info: MetricInfo;
}) {
  if (!recorded) {
    return <p className="muted">{info.notRecorded}</p>;
  }
  if (entries.length === 0) {
    return <p className="muted">{info.empty}</p>;
  }
  return (
    <ul className="bars">
      {entries.map((entry) => (
        <li key={`${entry.instance ?? 'pid'}-${entry.pid}`} className="bars__row bars__row--process">
          <span className="bars__name">
            {entry.name} {!entry.name.startsWith('pid ') && <span className="muted">{`pid ${entry.pid}`}</span>}
          </span>
          <span className="bars__track" aria-hidden="true">
            <span className="bars__fill" style={{ width: `${Math.min(100, (entry.value / scale) * 100)}%` }} />
          </span>
          <span className="bars__value">{info.format(entry.value)}</span>
          {entry.peak !== null && <span className="bars__peak muted">peak {info.format(entry.peak)}</span>}
        </li>
      ))}
    </ul>
  );
}

function MetricCard({ metric, rangeSecs }: { metric: ActivityMetricView; rangeSecs: number }) {
  const info = METRICS[metric.id];
  const headingId = `activity-${metric.id}`;
  // One scale for both windows, so the bar of the same program can be compared between the last minute and the range.
  const scale = Math.max(1e-9, ...metric.now.entries.map((e) => e.value), ...metric.range.entries.map((e) => e.value));
  return (
    <section className="card card--wide" aria-labelledby={headingId}>
      <h2 id={headingId}>{info.title}</h2>
      <p className="muted">{info.note}</p>
      <div className="activity__columns">
        <div>
          <h3>Right now</h3>
          <Entries entries={metric.now.entries} recorded={metric.now.recorded} scale={scale} info={info} />
        </div>
        <div>
          <h3>Over the last {rangeLabel(rangeSecs)}</h3>
          <Entries entries={metric.range.entries} recorded={metric.range.recorded} scale={scale} info={info} />
        </div>
      </div>
    </section>
  );
}

function ActivityBody({ data, rangeSecs }: { data: ActivityView; rangeSecs: number }) {
  return (
    <div className="grid">
      <p className="muted card--wide">
        Right now is the last minute. The busiest {data.metrics.length === 0 ? '' : 'three '}programs for each metric,
        next to the same ranking over the range you choose.
      </p>
      {data.metrics.map((metric) => (
        <MetricCard key={metric.id} metric={metric} rangeSecs={rangeSecs} />
      ))}
    </div>
  );
}

export function Activity() {
  const api = useApi();
  const [rangeSecs, setRangeSecs] = useState(DEFAULT_RANGE_SECS);
  const result = usePolled(() => api.activity(rangeSecs), REFRESH_MS, `activity:${rangeSecs}`);

  return (
    <>
      <div className="toolbar">
        <RangePicker value={rangeSecs} onChange={setRangeSecs} />
      </div>
      <DataGate result={result}>{(data) => <ActivityBody data={data} rangeSecs={rangeSecs} />}</DataGate>
    </>
  );
}
