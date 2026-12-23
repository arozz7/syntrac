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
