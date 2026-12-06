import type { MemoryView } from '../api/types';
import { formatBytes, formatPercent } from '../format';

interface Row {
  key: string;
  name: string;
  detail?: string;
  bytes: number;
  peak?: number;
  kind: 'process' | 'rest' | 'unattributed';
}

/**
 * Who held the memory, as the physical memory (RAM, the working set) each program held, averaged over the period. The rows add up to
 * the memory in use, with two special rows: the programs outside the heaviest list, and the memory no listed program holds (the system
 * itself, and programs the collector cannot read). The second is shown rather than hidden, so a gap is never silent.
 */
export function MemoryContributors({ memory }: { memory: MemoryView }) {
  if (memory.windowSamples === 0) {
    return <p className="muted">There are no memory samples in this period.</p>;
  }
  const rows: Row[] = [
    ...memory.processes.map<Row>((p) => ({
      key: `${p.instance ?? 'pid'}-${p.pid}`,
      name: p.name,
      // A process already named by its pid ("pid 9392") would otherwise show it twice.
      detail: p.name.startsWith('pid ') ? undefined : `pid ${p.pid}`,
      bytes: p.avgBytes,
      peak: p.peakBytes,
      kind: 'process',
    })),
    { key: 'rest', name: 'All other programs', bytes: memory.othersAvgBytes, kind: 'rest' },
    {
      key: 'unattributed',
      name: 'Not held by a listed program',
      bytes: memory.unaccountedAvgBytes,
      kind: 'unattributed',
    },
  ];
  const widest = Math.max(...rows.map((r) => r.bytes), 1);
  const usedShare = memory.systemTotalBytes > 0 ? (memory.systemAvgUsedBytes / memory.systemTotalBytes) * 100 : 0;

  return (
    <>
      <p className="muted">
        In use on average {formatBytes(memory.systemAvgUsedBytes)} of {formatBytes(memory.systemTotalBytes)} (
        {formatPercent(usedShare)}), peak {formatBytes(memory.systemPeakUsedBytes)}, over {memory.windowSamples}{' '}
        samples. Each program&apos;s figure is the physical memory it held.
      </p>
      <ul className="bars">
        {rows.map((row) => (
          <li key={row.key} className={`bars__row bars__row--${row.kind}`}>
            <span className="bars__name">
              {row.name} {row.detail && <span className="muted">{row.detail}</span>}
            </span>
            <span className="bars__track" aria-hidden="true">
              <span className="bars__fill" style={{ width: `${Math.min(100, (row.bytes / widest) * 100)}%` }} />
            </span>
            <span className="bars__value">{formatBytes(row.bytes)}</span>
            {row.peak !== undefined && <span className="bars__peak muted">peak {formatBytes(row.peak)}</span>}
            {row.kind === 'unattributed' && (
              <span className="bars__note muted">
                The system itself (kernel, drivers, compressed memory) and programs the collector cannot read.
              </span>
            )}
          </li>
        ))}
      </ul>
    </>
  );
}
