// Sample data for the Settings page (see fakeApi.ts).

import type { DataLocationView, MoveOutcome, MoveProgress } from '../api/types';

const GB = 1024 ** 3;

export function dataLocationView(overrides: Partial<DataLocationView> = {}): DataLocationView {
  return {
    databasePath: 'O:\\Syntrac\\data\\syntrac.db',
    databaseBytes: 6 * GB,
    driveFreeBytes: 120 * GB,
    databaseFound: true,
    moveAvailable: true,
    ...overrides,
  };
}

export function moveOutcome(overrides: Partial<MoveOutcome> = {}): MoveOutcome {
  return { state: 'checked', mode: 'copy', lines: ['Plan: copy 6144.0 MB'], ...overrides };
}

export function moveProgress(overrides: Partial<MoveProgress> = {}): MoveProgress {
  return {
    label: 'Checking the current database',
    doneBytes: 2 * GB,
    totalBytes: 6 * GB,
    estimate: true,
    ...overrides,
  };
}
