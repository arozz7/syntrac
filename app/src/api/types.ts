// Mirrors the view models in app/src-tauri/src/views.rs and health.rs (camelCase on the wire).
// Times are milliseconds since the Unix epoch.

export * from './programTypes';
export * from './networkTypes';
export * from './findingTypes';
export * from './mapTypes';
export * from './processTreeTypes';
export * from './activityTypes';
export * from './settingsTypes';

/** What a data call produced. `state` decides which screen to show. */
export type Data<T> =
  | { state: 'ok'; data: T }
  | { state: 'no_database'; message: string }
  | { state: 'schema_mismatch'; message: string }
  | { state: 'error'; message: string };

export type HealthState = 'running' | 'stale' | 'degraded' | 'offline' | 'unknown';

export interface HealthView {
  state: HealthState;
  message: string;
  version: string | null;
  pid: number | null;
  uptimeSecs: number | null;
  etwDropped: number | null;
  /** Events dropped in the last hour only (null from a collector that cannot say). */
  etwDroppedLastHour: number | null;
  /** Seconds since ETW last delivered an event (null when ETW is not running). */
  etwSilentSecs: number | null;
  dataAgeSecs: number | null;
  /** The database and its drive, as the collector last measured them (null when it does not say). */
  storage: StorageView | null;
}

export interface SystemPointView {
  tsMs: number;
  cpuPercent: number;
  memoryPercent: number;
  netReceivedBytes: number;
  netSentBytes: number;
  diskReadBytes: number;
  diskWriteBytes: number;
  /** The busiest GPU engine (a share of ONE engine, not of the machine); null when the GPU counters were not available. */
  gpuPercent: number | null;
}

export interface ProcessCpuView {
  instance: string | null;
  pid: number;
  name: string;
  imagePath: string | null;
  avgPercent: number;
  peakPercent: number;
  samplesPresent: number;
}

export interface CpuView {
  windowSamples: number;
  systemAvgPercent: number;
  othersAvgPercent: number;
  /** System CPU that no measured process explains (interrupt/driver time, unreadable processes). */
  unaccountedAvgPercent: number;
  processes: ProcessCpuView[];
}

export interface ProcessGpuView {
  instance: string | null;
  pid: number;
  name: string;
  imagePath: string | null;
  /** A share of the program's busiest GPU engine (not of the machine), averaged over the samples that had a GPU reading. */
  avgPercent: number;
  peakPercent: number;
  memoryPeakBytes: number;
}

/** Who used the GPU in the period. The shares are of ONE engine, so they do not add up to the system figure. */
export interface GpuView {
  /** How many samples of the period had a GPU reading; 0 means the counters were not available (never "idle"). */
  readingSamples: number;
  systemAvgPercent: number;
  systemPeakPercent: number;
  /** The largest single share of any program that is not listed. */
  othersPeakPercent: number;
  processes: ProcessGpuView[];
}

export interface ProcessMemoryView {
  instance: string | null;
  pid: number;
  name: string;
  imagePath: string | null;
  /** Physical memory the program held (its working set), averaged over the period; samples it was absent from count as zero. */
  avgBytes: number;
  peakBytes: number;
  samplesPresent: number;
}

/** Who held the memory in the period. The rows add up: the listed programs, the others and the unaccounted part make the memory in use. */
export interface MemoryView {
  windowSamples: number;
  systemAvgUsedBytes: number;
  systemPeakUsedBytes: number;
  systemTotalBytes: number;
  othersAvgBytes: number;
  /** Memory in use that no listed program holds: the system itself (kernel, drivers, compressed memory) and unreadable programs. */
  unaccountedAvgBytes: number;
  processes: ProcessMemoryView[];
}

export interface DestinationView {
  remoteAddr: string;
  remotePort: number;
  bytesSent: number;
  bytesReceived: number;
  flowCount: number;
  processCount: number;
}

export interface OverviewView {
  fromMs: number;
  toMs: number;
  system: SystemPointView[];
  cpu: CpuView;
  gpu: GpuView;
  memory: MemoryView;
  destinations: DestinationView[];
}

export interface ProcessListParams {
  runningOnly: boolean;
  search?: string;
  limit?: number;
}

export interface ProcessRowView {
  id: string;
  pid: number;
  parentId: string | null;
  name: string;
  imagePath: string;
  commandLine: string | null;
  startedMs: number;
  endedMs: number | null;
  /** The exit time is only an upper bound: the process exited while the collector was not running. */
  endedApproximate: boolean;
  running: boolean;
}

export interface ConnectionRowView {
  startMs: number;
  endMs: number;
  processId: string | null;
  pid: number;
  name: string;
  protocol: 'tcp' | 'udp';
  remoteAddr: string;
  remotePort: number;
  bytesSent: number;
  bytesReceived: number;
  opened: number;
  closed: number;
  failed: number;
}

/** One completed hour (UTC) of the machine as a whole, from the hourly rollups. */
export interface SystemHourView {
  hourMs: number;
  /** The samples the hour is built from; used to weight averages when hours are grouped into days. */
  samples: number;
  cpuAvgPercent: number;
  cpuMaxPercent: number;
  memoryAvgPercent: number;
  memoryMaxPercent: number;
  netReceivedBytes: number;
  netSentBytes: number;
  diskReadBytes: number;
  diskWriteBytes: number;
  othersCpuAvgPercent: number;
  /** The busiest GPU engine (a share of ONE engine, not of the machine), averaged over the hour; null when the GPU counters were not available. */
  gpuAvgPercent: number | null;
  gpuMaxPercent: number | null;
}

export interface SystemHistoryView {
  fromMs: number;
  toMs: number;
  /** Where the history begins (the oldest rollup), whatever range was asked for. */
  historyStartsMs: number | null;
  /** Completed hours only, oldest first. A missing hour is a gap, never a zero. */
  hours: SystemHourView[];
}

/** The answer to a change request: the service's own words when it refuses. */
export interface WriteOutcome {
  ok: boolean;
  id: number | null;
  message: string | null;
}

export type StorageLevel = 'ok' | 'trimming' | 'paused';

export interface StorageView {
  level: StorageLevel;
  /** Bytes of live data in the database file. */
  databaseLiveBytes: number;
  databaseFileBytes: number;
  driveFreeBytes: number;
  /** Milliseconds since the Unix epoch; null when there is none yet. */
  oldestDetailMs: number | null;
  oldestRollupMs: number | null;
  /** Hours of detail the storage guard has trimmed early since the service started. */
  trimmedHoursTotal: number;
}
