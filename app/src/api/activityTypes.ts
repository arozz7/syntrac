// What the Activity page shows: the busiest programs per metric, over the last minute and over the chosen range.

export interface ActivityEntryView {
  instance: string | null;
  pid: number;
  name: string;
  imagePath: string | null;
  /**
   * CPU and GPU: a percentage (of the whole machine; of the program's busiest GPU engine). Memory and network: bytes (the memory held on
   * average; bytes sent plus received).
   */
  value: number;
  /** The highest value in the window; absent for the network. */
  peak: number | null;
}

export interface ActivityWindowView {
  /** False when nothing was recorded for the metric in the window (no samples; for the GPU, no counters): never shown as idle. */
  recorded: boolean;
  /** Busiest first, at most three, only programs with something to report. */
  entries: ActivityEntryView[];
}

export type ActivityMetricId = 'cpu' | 'memory' | 'gpu' | 'network';

export interface ActivityMetricView {
  id: ActivityMetricId;
  now: ActivityWindowView;
  range: ActivityWindowView;
}

export interface ActivityView {
  fromMs: number;
  toMs: number;
  nowFromMs: number;
  nowWindowSecs: number;
  metrics: ActivityMetricView[];
}
