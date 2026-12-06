// Sample data for the Activity page (see fakeApi.ts).

import type { ActivityEntryView, ActivityView, ActivityWindowView } from '../api/types';
import { NOW } from './fakeHome';

const GB = 1024 ** 3;
const MB = 1024 ** 2;

export function activityEntry(name: string, value: number, pid: number, peak: number | null = null): ActivityEntryView {
  return { instance: `inst-${pid}`, pid, name, imagePath: `C:\\apps\\${name}`, value, peak };
}

export function activityWindow(entries: ActivityEntryView[], recorded = true): ActivityWindowView {
  return { recorded, entries };
}

/** B is busy in the last minute, A over the range; the GPU was recorded only over the range; nothing used the network in the last minute. */
export function activityView(overrides: Partial<ActivityView> = {}): ActivityView {
  return {
    fromMs: NOW - 900_000,
    toMs: NOW,
    nowFromMs: NOW - 60_000,
    nowWindowSecs: 60,
    metrics: [
      {
        id: 'cpu',
        now: activityWindow([activityEntry('b.exe', 30, 2, 30), activityEntry('a.exe', 2, 1, 2)]),
        range: activityWindow([activityEntry('a.exe', 21, 1, 40), activityEntry('b.exe', 15, 2, 30)]),
      },
      {
        id: 'memory',
        now: activityWindow([activityEntry('devenv.exe', 4 * GB, 3, 6 * GB)]),
        range: activityWindow([
          activityEntry('devenv.exe', 3.5 * GB, 3, 6 * GB),
          activityEntry('Code.exe', 2 * GB, 4, 3 * GB),
        ]),
      },
      {
        id: 'gpu',
        now: activityWindow([], false),
        range: activityWindow([activityEntry('toolx.exe', 42, 7, 84)]),
      },
      {
        id: 'network',
        now: activityWindow([]),
        range: activityWindow([activityEntry('updater.exe', 1.5 * MB, 9)]),
      },
    ],
    ...overrides,
  };
}
