import { useEffect, useState } from 'react';
import { useApi } from '../api/ApiContext';
import type { MoveProgress } from '../api/types';

const POLL_MS = 1500;
const TICK_MS = 1000;

/**
 * While `active`, asks how far a running check or move has got and counts the seconds it has been going. Starts from nothing every
 * time it becomes active, so the step of an earlier run is never shown. A reading that fails keeps the last good one.
 */
export function useMoveProgress(active: boolean): { progress: MoveProgress | null; elapsedSeconds: number } {
  const api = useApi();
  const [progress, setProgress] = useState<MoveProgress | null>(null);
  const [elapsedSeconds, setElapsedSeconds] = useState(0);

  useEffect(() => {
    if (!active) {
      return undefined;
    }
    let cancelled = false;
    const startedAt = Date.now();
    const read = () => {
      api
        .moveProgress()
        .then((next) => {
          if (!cancelled && next !== null) {
            setProgress(next);
          }
        })
        .catch(() => {
          // Progress is a courtesy: the report at the end does not depend on it.
        });
    };
    read();
    const poll = setInterval(read, POLL_MS);
    const tick = setInterval(() => setElapsedSeconds(Math.floor((Date.now() - startedAt) / 1000)), TICK_MS);
    return () => {
      cancelled = true;
      clearInterval(poll);
      clearInterval(tick);
      // Cleared as the run ends, so the next one starts from nothing and never shows this one's step.
      setProgress(null);
      setElapsedSeconds(0);
    };
  }, [active, api]);

  return { progress, elapsedSeconds };
}
