import { useState } from 'react';
import { useApi } from '../api/ApiContext';
import type { DataLocationView, MoveMode, MoveOutcome } from '../api/types';
import { formatBytes } from '../format';
import { useMoveProgress } from '../hooks/useMoveProgress';
import { usePolled } from '../hooks/usePolled';
import { MoveProgress } from './MoveProgress';
import '../theme/settings.css';

const REFRESH_MS = 5000;

function describeMode(mode: MoveMode | null, folder: string, size: number): string {
  if (mode === 'use_existing') {
    return `A database is already in ${folder}\\data. It will be checked, and the collector pointed at it; nothing is copied.`;
  }
  return `The database (${formatBytes(size)}) will be copied to ${folder}\\data, the copy proved identical, and then the collector switched to it.`;
}

function Location({ location }: { location: DataLocationView }) {
  return (
    <dl className="settings__facts">
      <dt>Database</dt>
      <dd>
        <code>{location.databasePath}</code>
        {!location.databaseFound && <span className="muted"> (not found there)</span>}
      </dd>
      <dt>Size</dt>
      <dd>{formatBytes(location.databaseBytes)}</dd>
      <dt>Free on that drive</dt>
      <dd>{location.driveFreeBytes === null ? 'Not known' : formatBytes(location.driveFreeBytes)}</dd>
    </dl>
  );
}

function Report({ outcome }: { outcome: MoveOutcome }) {
  const headline = {
    checked: 'The check passed. Nothing has been changed yet.',
    moved:
      'Done. The collector now keeps its data in the new folder. The old files were not deleted: remove them yourself when you are satisfied.',
    failed: 'It did not work. Nothing was lost: the collector was put back on the database it had.',
    cancelled: 'Windows did not get permission, so nothing was changed.',
    unavailable: 'Moving the data is only possible in an installed SYNTRAC.',
  }[outcome.state];
  return (
    <div role={outcome.state === 'failed' ? 'alert' : 'status'}>
      <p>{headline}</p>
      {outcome.lines.length > 0 && <pre className="settings__log">{outcome.lines.join('\n')}</pre>}
    </div>
  );
}

function DataLocation() {
  const api = useApi();
  const location = usePolled(() => api.dataLocation(), REFRESH_MS, 'data-location');
  const [folder, setFolder] = useState('');
  const [busy, setBusy] = useState<'check' | 'move' | null>(null);
  // The folder that passed a check, so the move is offered only for exactly what was checked.
  const [checkedFolder, setCheckedFolder] = useState<string | null>(null);
  const [outcome, setOutcome] = useState<MoveOutcome | null>(null);

  const run = async (dryRun: boolean) => {
    setBusy(dryRun ? 'check' : 'move');
    setOutcome(null);
    const result = await api.moveData(folder, dryRun);
    setBusy(null);
    setOutcome(result);
    setCheckedFolder(dryRun && result.state === 'checked' ? folder : null);
  };

  const { progress, elapsedSeconds } = useMoveProgress(busy !== null);
  const canMove = checkedFolder !== null && checkedFolder === folder && busy === null;

  return (
    <section className="card card--wide" aria-labelledby="settings-data">
      <h2 id="settings-data">Data location</h2>
      {location === undefined && <p className="muted">Reading…</p>}
      {location === null && <p className="muted">The program could not say where the database is.</p>}
      {location && <Location location={location} />}
      {location && !location.moveAvailable && (
        <p className="muted">Moving the data is only possible in an installed SYNTRAC.</p>
      )}
      {location?.moveAvailable && (
        <>
          <p className="muted">
            Move the database to another disk inside this machine (not USB, not a network drive). Windows asks for
            administrator permission to do it. The old files are never deleted.
          </p>
          <div className="toolbar">
            <label>
              New folder for the data{' '}
              <input
                className="field"
                type="text"
                value={folder}
                placeholder="D:\Syntrac"
                disabled={busy !== null}
                onChange={(event) => {
                  setFolder(event.target.value);
                  setOutcome(null);
                }}
              />
            </label>
            <button
              type="button"
              className="range__button"
              disabled={busy !== null || folder.trim() === ''}
              aria-busy={busy === 'check'}
              onClick={() => void run(true)}
            >
              {busy === 'check' ? 'Checking…' : 'Check the folder'}
            </button>
            <button
              type="button"
              className="range__button"
              disabled={!canMove}
              aria-busy={busy === 'move'}
              onClick={() => void run(false)}
            >
              {busy === 'move' ? 'Moving…' : 'Move the data'}
            </button>
          </div>
          {busy === 'move' && (
            <p className="muted">
              Windows asks for administrator permission first, then the move starts. Keep this window open.
            </p>
          )}
          {busy !== null && <MoveProgress progress={progress} elapsedSeconds={elapsedSeconds} />}
          {canMove && outcome?.state === 'checked' && (
            <p>{describeMode(outcome.mode, checkedFolder, location.databaseBytes)}</p>
          )}
          {outcome && <Report outcome={outcome} />}
        </>
      )}
    </section>
  );
}

export function Settings() {
  return (
    <div className="grid">
      <DataLocation />
    </div>
  );
}
