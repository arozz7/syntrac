// What the Settings page shows: where the database is, and the outcome of checking or moving it to another folder.

export interface DataLocationView {
  databasePath: string;
  /** The database file and its write-ahead log. */
  databaseBytes: number;
  /** Free room on the drive the database is on; null when Windows could not say. */
  driveFreeBytes: number | null;
  databaseFound: boolean;
  /** False in a build that was not installed (nothing to run the move with), for example the demo. */
  moveAvailable: boolean;
}

/** Where a running check or move has got to: the step, and how many bytes of that step's work are done. */
export interface MoveProgress {
  /** What it is doing now, for example "Copying the database". */
  label: string;
  doneBytes: number;
  /** 0 when the size of the step's work is not known. */
  totalBytes: number;
  /** True when doneBytes is a guess (the integrity check says nothing until it ends, so its reading is measured from outside). */
  estimate: boolean;
}

/** `checked`: only a check, the move would work. `cancelled`: the administrator prompt was declined. */
export type MoveState = 'checked' | 'moved' | 'failed' | 'cancelled' | 'unavailable';

/** `copy`: the database is copied there. `use_existing`: a database is already in the folder, so nothing is copied. */
export type MoveMode = 'copy' | 'use_existing';

export interface MoveOutcome {
  state: MoveState;
  mode: MoveMode | null;
  /** What the script said, to show as it is. */
  lines: string[];
}
