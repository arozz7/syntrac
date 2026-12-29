# Phase D4: purge in short passes, warn about recent drops (0.9.3)

## Why
After the database moved to `G:` the app said "1197747 ETW events were dropped because it fell behind". The service log showed the
drops came in bursts, each while one purge held the database's single writer (about two minutes for 29 000 events on a busy drive)
and the collector loop could not drain ETW. The buffer holds 65 536 events, about 80 seconds at 780 events a second.

## Changes
- `syntrac-core`: `PurgeSlice { counts, more_remains }`; `Retention::purge_slice(cutoff, max_events)`;
  `StorageStats::reclaim_some_space(max_pages)` (default: the full reclaim).
- `syntrac-store`: `purge_slice` finds the timestamp of the last event of the pass by the time index, deletes up to it (flows first,
  as before), and runs to the cutoff only when nothing due is left. `reclaim_some_space` frees at most N pages, folds the log in
  without waiting, and truncates it only above 4 096 pages.
- `syntrac-testkit`: the same `purge_slice` for the in-memory repository; three contract tests run against both stores.
- `syntrac-service::collector`: a pass is 1 000 events (`PURGE_SLICE_EVENTS`), the next one a second later while more remains;
  reclaim is 2 048 pages; the log line gains `more` and `purge_ms`.
- `syntrac-ipc`: `EtwStatus.dropped_last_hour` (optional, so old and new versions still talk).
- `syntrac-service::status_board`: keeps a reading of the drop counter every ten seconds for an hour (bounded), reports the drops of
  the last hour; the text status prints it.
- App: the health message and the status banner name the last hour when the service says it; an older service still gets the
  lifetime total.

## Not changed
- `purge_before` (full) is unchanged; the storage guard and tests still use it.
- The ETW buffer size is unchanged: a bigger one only delays the same stall.

## Tests
Contract: sliced purge ends where a full purge would, never leaves a flow without its event, nothing due removes nothing. Store:
bounded reclaim. Service: one busy hour goes in passes of 1 000, 1 000, 500; status board last-hour counts and bounded history.
App: health message and banner.
