import type { MoveProgress as Progress } from '../api/types';
import { formatBytes, formatDuration } from '../format';

/** After this long a slow disk is the likely reason for no news, and the page says so. */
const REASSURE_AFTER_SECONDS = 120;

/**
 * The share of the step done, rounded down, or null when its size is not known. Never 100: a step is over when the next one is
 * announced (or the report arrives), and a measured figure can run a little past the size it is measured against.
 */
export function progressPercent(done: number, total: number): number | null {
  if (total <= 0) {
    return null;
  }
  return Math.min(99, Math.max(0, Math.floor((done / total) * 100)));
}

interface Props {
  /** What the script last reported; null before it has said anything. */
  progress: Progress | null;
  elapsedSeconds: number;
}

/** Which step a check or move is on, how far it has got, and for how long it has been going. */
export function MoveProgress({ progress, elapsedSeconds }: Props) {
  const percent = progress ? progressPercent(progress.doneBytes, progress.totalBytes) : null;
  const label = progress?.label ?? 'Starting…';
  return (
    <div className="settings__progress" role="status">
      <p className="settings__progress-label">{label}</p>
      <div
        className={`settings__bar${percent === null ? ' settings__bar--unknown' : ''}`}
        role="progressbar"
        aria-label={label}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={percent ?? undefined}
      >
        {percent !== null && <div className="settings__bar-fill" style={{ width: `${percent}%` }} />}
      </div>
      <p className="muted">
        {progress && percent !== null && (
          <>
            {progress.estimate ? 'about ' : ''}
            {percent}% ({formatBytes(progress.doneBytes)} of {formatBytes(progress.totalBytes)}) ·{' '}
          </>
        )}
        {formatDuration(elapsedSeconds)} so far
      </p>
      {elapsedSeconds >= REASSURE_AFTER_SECONDS && (
        <p className="muted">
          Still working. A large database on a slow disk can take a long time; keep this window open.
        </p>
      )}
    </div>
  );
}
