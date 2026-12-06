# Phase D1: "Who is using memory" on the Overview (2026-12-06)

Asked for by the owner: a card next to *Who is using the CPU* and *the GPU* that names the programs holding the memory. The owner confirmed the figure
is the **physical memory a program holds** (its working set; the collector records sysinfo's `process.memory()`, which is that on Windows).

## What changed
- `syntrac-core`: `MemoryBreakdown` / `MemoryContribution` (`metrics.rs`) and `MetricsRepository::memory_breakdown(from, to, limit)` (`ports.rs`).
  Per program: average bytes over **all** samples in the window (a sample it was absent from counts as zero, as for the CPU), peak bytes, samples
  present. Window totals: memory in use (average and peak), installed memory, the long tail's average, and the part **no listed program holds**
  (in use minus listed minus tail, never below zero; the limit hides programs from the list but not from this arithmetic). Ties are broken by pid.
- `syntrac-store` (SQL over `process_metrics` and `system_metrics`) and `syntrac-testkit` (in-memory): both implement it. **No schema change, no migration**:
  the per-sample memory was already stored.
- `app/src-tauri` `views.rs`: `MemoryView` / `ProcessMemoryView` on `OverviewView`. `app/src`: `MemoryContributors.tsx`, the card on `Overview.tsx`
  (between the CPU and GPU cards), types and fake data.
- Tests, written first: six repository contract tests (run against both implementations: averaging with absent samples as zero, window bounds, ranking
  and limit, the tail and the unaccounted part, the empty window, never negative, a program without an owner), two Tauri view tests, four React tests.
- Docs: `docs/USER-GUIDE.md` (Overview).

## Things to know
- The rows are labelled so they cannot be confused with the CPU card's: "All other programs" and "Not held by a listed program".
- Working sets of different programs can count a shared page twice, so the listed programs can add up to more than the memory in use; the
  unaccounted row is then 0 rather than negative.
- The figure is an average over the period; a program that held 4 GB for half of a 15-minute window shows 2 GB with a 4 GB peak.

## Not done yet
- Phase 2, the **Activity** page (top 3 per metric, now versus range), is planned and not started.
