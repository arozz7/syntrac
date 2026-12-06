# Phase D2: the Activity page (2026-12-06)

Asked for by the owner: "capture what is actively busy across the various metrics, like the top 3 apps". Agreed scope: the top 3 programs per metric,
**right now versus the chosen range**. Not an observability product (no logs, traces or rules), and nothing new is stored.

## What changed
- `syntrac-core`: `ProgramTraffic` (`flow.rs`) and `FlowQueries::top_programs_by_traffic(from, to, limit)` (`ports.rs`): programs ranked by bytes sent plus
  received, one program per process instance (unowned traffic is one program per reported PID), loopback not counted, ties by pid.
- `syntrac-store` (`events.rs`, one `GROUP BY` over `flows`) and `syntrac-testkit` (in-memory): both implement it. No schema change.
- `app/src-tauri/src/activity.rs` (new, so `views.rs` does not grow): `activity(repo, now, range_secs)` asks the CPU, memory, GPU breakdowns and the traffic
  query twice, for the last minute (`NOW_WINDOW_SECS = 60`) and for the range, keeps the top `TOP_ACTIVITY = 3` with something to report, and says per
  window whether the metric was recorded at all (the GPU only when counters were available; the network always, since no traffic is a real answer).
  Command `get_activity`; `views.rs` helpers made `pub(crate)`.
- `app/src`: `Activity.tsx` and a sidebar entry "Activity" after Overview, `activityTypes.ts`, `api.activity`, fake data, CSS for the two columns. One bar
  scale per metric across both windows, so the same program's bar compares between the last minute and the range.
- Tests, written first: four repository contract tests (both stores), eight view-model tests (`tests/activity.rs`), seven page tests and one App navigation
  test. Docs: `docs/USER-GUIDE.md`.

## Things to know
- No disk card: stored disk figures are per machine, not per program.
- "Right now" averages the last minute; the network's last-minute list depends on flow windows, so a quiet minute can legitimately be empty.
- A program is listed by its process instance, so a program with several processes (a browser) appears once per process, as on the Overview.

## Not done
- A single row per program across all metrics (a program busy in two metrics) was considered and left out of this first cut.
- Not looked at on real data yet: the running app is an older build.
