# Plan: sorting, the remaining network views, and findings (alerts that learn)

Status: APPROVED 2026-11-16 (S1, N1, N2, F1 to F4 as written; toast delivery is enough; D1 as written). N3 (reverse DNS) is DOCUMENTED ONLY, not to be implemented. F5 (known patterns) was APPROVED as written on 2026-11-17: **F5a and F5b are built** (`aiChangeLog/phase-F5a.md`, `phase-F5b.md`, `docs/PATTERNS.md`); F5c (hash-list import, beaconing) was SKIPPED by the user on 2026-11-17: no hash source to import from; it can be reopened later.

Progress: **S1 built** (`aiChangeLog/phase-S1.md`), **N1 and N2 built** (`aiChangeLog/phase-N1-N2.md`). N2 needed no index (measured: 5 ms
without one on the real data, an index made no difference), so the schema numbers below shift down by one: **F1 is v13, F2's
`identity_history` is v14**. N1 opens an owner in place instead of in the pop-up. **F1 built** (`aiChangeLog/phase-F1.md`, schema v13): findings, expectations and detection state, the pipe commands, the detect worker (off by default, no detectors yet) and the Findings tab. **F2 built** (`aiChangeLog/phase-F2.md`, schema v14 as `identity_changes`): the new program, new start entry, changed file and new account rules, the backtest example, and a folder scope for "always expected" (added after the backtest showed that a developer machine creates new unsigned programs in new folders all the time). The fifth F2 rule, "new network owner for a program", moves to F4 with the digest (it needs the per-program address list and the owner data, and belongs with the new-destination digest). **F3 built** (`aiChangeLog/phase-F3.md`, schema v15 as `findings.level`): the usage rules, "raise the limit to this level", and the usage replay in the backtest. Differences from the plan: the CPU floor is half of one core of the machine (the backtest showed a flat 25% of the whole machine could never fire: the busiest program's busiest hour was 4.4%); the machine-wide disk finding is not built (per-program disk was never possible; machine-wide disk stays a later idea). **F4 built** (`aiChangeLog/phase-F4.md`): the review screen, the digest, the new-network-owner rule, the open-findings badge, "new since you last looked", and toasts (the user approved the official Tauri notification plugin on 2026-11-17). F5 is next, after the user has reviewed its pattern list.

## Goals
1. Let the user sort the tables (frontend only).
2. Build the network ideas left over from T3: "Top owners", "where does this program connect". Reverse DNS as its own opt-in slice (N3), with a recommendation against it that the user decides.
3. Tell the user when something NEW appears or something uses MORE than expected, and let the user teach SYNTRAC what is expected, without hidden learning and without ever calling an anomaly "malicious" (docs/PLAN.md: unusual, suspicious, confirmed).

## Decisions I recommend (the user can change any of them)
| # | Decision | Recommendation |
|---|---|---|
| D1 | Learning | No silent waiting period for usage: rollups are kept for ever, so a 14-day baseline exists the day detection is switched on. The "new" rules only look at things first seen AFTER the switch-on moment; everything older is "already here" and goes to a "Review what is here today" screen to confirm in batches. The backtest (below) decides whether any silent wait is still needed |
| D2 | What "expected" covers | Always scoped, never global. The click offers the narrowest sensible scope first (this program group: same signer or product, same folder), then wider ones. An expectation for one program never covers a different program that merely looks like it |
| D3 | How the baseline adapts | It does NOT adapt silently. A baseline is built from the program's own past hours, leaving out hours that raised a finding, and a limit moves only when the user says so ("raise the limit to what I just saw"). This blunts a program that grows slowly to hide |
| D4 | Delivery | A "Findings" tab with a count badge, plus a Windows toast while the app is running (the SYSTEM service cannot show toasts on your desktop). No always-on tray helper for now; when the app opens it says "N new since you last looked" |
| D5 | New destinations | A digest, not alerts (there are about 2,100 destinations and new ones appear daily). A new destination becomes a finding only when it adds a NEW OWNER for a program that had none, or is first talked to by a program that is itself new or unsigned |
| D6 | Reverse DNS | Plan it (N3), off by default, but I recommend declining it: measured on the live database, 2,017 of 2,318 destinations (87%) already have a name from the machine's own DNS answers, 59 of the 301 without one are private or multicast addresses, so reverse DNS could only add names for about 240 public addresses (10%), many of which would be generic provider names, and it sends each address to a DNS server |

## Slice S1: sorting (frontend only, no schema, no service change)
- A pure `sortRows(rows, column, direction)` (stable; empty values last in both directions; numbers numerically, text case-insensitively, dates by time) and a `SortHeader` (a real button inside the `th`, `aria-sort`, a visible arrow, keyboard works). A `useSort` hook keeps the choice for the session.
- Tables: Processes, Connections, Overview, Network history, Programs history, New destinations, Known programs, destination detail.
- Honest limit: where the server returns a "top N" list, sorting reorders only the rows shown, and the table says so ("sorted within the 25 shown"). A later option is to ask the server for a different top-N by column; not in S1.
- Tests first: `sortRows` (numbers, text, empty values, stable ties, direction toggle), `SortHeader` (click, Enter, aria-sort), one table test for each kind of column.

## Slice N1: Top owners
Read-only. Sums `rollup_traffic_hour` per destination over the chosen range, looks each address up in the owner data at display time (as the Network tab already does), and groups by owner: bytes, flows, destinations, programs. A row opens the same pop-up (the destinations of that owner). No schema change. Tests first: grouping and ranking (pure), store query plan, the "no owner data yet" state.

## Slice N2: where does this program connect
Read-only. In a program's history dialog: its destinations with owner and DNS names, first and last seen, and which of them are new. "Which destinations and which are new" comes from `exe_destinations (exe_id, addr)`, which already exists; BYTES per destination need `rollup_traffic_hour`, whose key starts with `hour_start` and whose only other index is `(addr, hour_start)`. So the bytes need a new index on `(exe_id, hour_start)` (additive, schema v13). The database is about 1.1 GB: the first step is to measure, on the copy, the index build time and the size growth, and to show both before the index is accepted; if the cost is too high, the dialog shows destinations without bytes. Tests first: contract on both stores, ranking, plan test.

## Slice N3: reverse DNS (DOCUMENTED ONLY: the user decided 2026-11-16 not to implement it)
Looks up the name of an address that has none, by asking the system resolver (a PTR query). It is the only feature that would send the user's destination addresses to another party (the DNS server in use), so: a separate setting `reverse_dns_allowed = false`, a confirmation dialog that says exactly that, its own row in `docs/THREAT-MODEL.md`, names cleaned by the shared text cleaner and cached in `address_names` with a source column (`seen_in_dns` versus `reverse_lookup`), shown labelled as "reverse lookup (not seen in your DNS traffic)". Limits: at most N lookups per minute, public addresses only, never private or multicast. Tests first: the rate limiter and the public-only filter (pure), a fake resolver. Built only if the user approves it after reading the numbers in D6.

## Slice F1: findings foundation (schema v14; v13 is the N2 index; if N2 needs no index, F1 is v13 and F2 is v14)
Ports and adapters, so the whole loop runs in memory without Windows.
- **Memory (repositories):** `FindingRepository` (`record`, `open`, `by_id`, `update_status`, `counts`), `ExpectationRepository` (`add`, `remove`, `list`, `matching(kind, subject)`), `DetectionState` (learning start, per-detector watermark).
- **Tools:** the service's detect worker thread (every few minutes, like the launch worker); a `Notifier` port (the app implements it as a toast; a fake for tests).
- **Reasoning loop (pure core):** `detect(now, facts, expectations, state) -> Vec<Candidate>` where facts come from read ports over what already exists (executables, rollups, launch records, identity). Then `reconcile(candidates, open findings)` dedupes by `dedupe_key` (kind + subject + window), applies cooldowns and a daily cap (overflow goes to the digest), and returns the writes.
- **Tables:** `findings` (id, kind, subject_key, severity tier, status, first_at, last_at, hits, evidence as capped text lines, `why` sentence, dedupe_key); `expectations` (id, kind, scope_key, params, note, created_at, source finding); `detect_state` (one row: learning start, per-kind watermarks). Additive, permanent (the purge of detail never touches them). Written only by the service.
- **Pipe requests (the app is read-only on the database):** `finding_list`, `finding_set_status` (open, expected, not expected, snoozed until), `expectation_add`, `expectation_remove`, `detection_status`. Same style as `owner_data_*`.
- **Statuses:** open -> expected (this time) | always expected (creates an expectation) | not expected (stays visible, marked as a concern) | snoozed | resolved (the condition ended). Every status change is stored with its time, so what the user told SYNTRAC is always visible and reversible.
- **UI:** a Findings tab: list sorted by newest, filter by status, each row with the plain "why", the evidence, and the buttons above; a "What you told SYNTRAC is expected" list with Remove; the learning-period banner.
- Tests first: reconcile (dedupe, cooldown, cap, reopen after resolve), expectation matching (scope never wider than chosen; a look-alike in another folder does not match), state transitions, learning period (no findings, baseline recorded), the contract suite on both stores, pipe round trips.

## Slice F2: things that are NEW (rules, no statistics)
Each rule is a pure function with a one-sentence "why" and the evidence it used.
| Rule | Fires when | Tier |
|---|---|---|
| New program | an executable first seen after the switch-on moment, no known product covers it, and it is NOT an update: a new path with the same signer in the same program group or known-product folder (self-updating apps put each version in a new folder) is recorded as an update, not raised | unusual; suspicious when unsigned, or in a user-writable folder (Temp, Downloads, AppData) |
| New start entry | a launch record (service, task, Run key, Startup file) first seen after the learning period | unusual; suspicious when its target is unsigned or user-writable |
| Changed file | the same path now has a different SHA-256 AND (signer changed, or signed became unsigned) | suspicious (same signer, new version: not a finding; recorded as an update) |
| New account | a program runs as an account it never used (for example SYSTEM) | unusual |
| New owner for a program | a program talks to a network owner it never did (needs owner data; otherwise the rule is off and says so) | unusual |
`Changed file` needs the identity facts of the previous inspection: a small `identity_history` table (path id, sha256, signer, status, seen_at; additive, schema v15) because `executable_identity` keeps only the latest row.
Tests first: one table-driven test per rule (fires, does not fire, covered by an expectation, before the switch-on moment, an update path of the same signer and group).

## Slice F3: USAGE above what is expected
Explainable statistics only (docs/PLAN.md decision 7), no machine learning.
- Per program and per hour, from `rollup_process_hour` and `rollup_traffic_hour`: CPU average, memory peak, bytes sent, bytes received. The system as a whole from `rollup_system_hour`.
- Baseline per program and metric: the 95th percentile and the maximum of its own hours in the last 14 days, leaving out hours that raised a finding; it needs at least 48 active hours before it is trusted ("not enough history" otherwise, shown, never guessed).
- A finding needs ALL of: above max(3 x the 95th percentile, 1.5 x the prior maximum), above an absolute floor (for example 100 MB sent in an hour, 25% CPU, 500 MB more memory), and sustained for 2 consecutive hours (a single hour only for bytes sent above 10 x the prior maximum, the exfiltration shape).
- The sentence says it in numbers: "Sent 2.1 GB in the hour from 14:00. In the 14 days before, its busiest hour was 310 MB and 95% of hours were under 120 MB."
- Buttons: Expected this time; Raise the limit to this level (stored as an expectation with the new ceiling); Not expected.
- All numbers are in `config/service.toml` (floors, multipliers, window, history needed).
- Covers per program: CPU, memory, bytes sent and bytes received. NOT disk per program: the stored per-program hourly rollup has no I/O columns (and "disk" here would only mean file I/O, not the physical disk anyway); disk exists only for the machine as a whole, so a machine-wide disk finding is the only disk alert possible, and per-program disk would need a new collection and rollup first.
- Known limit: no time-of-day or day-of-week pattern in v1 (a backup that runs every night is learned as "its busiest hour is high"); a seasonal baseline is a later slice if the backtest shows it is needed.

## Slice F4: review and delivery
- "Review what is here today": programs and start entries present at switch-on, grouped by product or signer, one click confirms a group as expected (creates expectations, and offers to add the product to Known programs, which is already the user's list of expected programs and suppresses the "new program" rule).
- Digest: new destinations and new owners of the last day (D5), shown on the Findings tab, not toasted.
- Toast: the app, while it runs, polls `detection_status` and raises one Windows toast per new suspicious finding (and one summary for unusual ones). Tauri notification plugin (new dependency: approval needed, which I will ask for in this slice). Never a toast for the digest.

## Slice F5: known patterns of rogue software (approved 2026-11-17; F5a and F5b BUILT, see docs/PATTERNS.md; F5c skipped by the user)
The user asked whether SYNTRAC can use known patterns of shady or rogue programs to identify them. Yes, as a fixed, reviewable set of rules that SYNTRAC ships with (no download at run time, nothing leaves the machine), each tied to a public technique name, and each limited to what SYNTRAC already records. They raise findings through the F1 machinery (same buttons, same expectations, same "why"), at most at the tier "suspicious": a pattern match is a reason to look, never a verdict.

**Where the patterns come from (checked 2026-11-16):**
- The technique catalogue of MITRE ATT&CK: free to use for research, development and commercial purposes if MITRE's copyright notice and licence are reproduced; no use of the name that implies endorsement. Each SYNTRAC rule cites its technique id (for example T1036.005, "masquerading: match legitimate name or location") as a label only, with the notice in `docs/`.
- SigmaHQ rules (licence DRL 1.1: use allowed with credit to the rule author wherever matches are shown) and the LOLBAS list (GPL-3.0, which would bind the whole project if bundled): their FILES are NOT copied. They are read as references for what is worth looking for, and each SYNTRAC rule is written from scratch against SYNTRAC's own data. Where a rule is directly inspired by one, the rule text names it.
- The rules cannot be a downloaded feed: the "no network except the one owner-data download" rule stays.

**Closed vocabulary, no scripting:** a rule is a small data entry (`config/patterns/*.toml`, embedded in the build) with an id, title, technique id, tier, a plain "why" and "benign reasons" text, and conditions chosen from a fixed list evaluated by pure code: name equals or within one edit of a list, folder under or not under a list of folders, signature state, signer in or not in a list, double extension, parent name, start-entry kind, "first network use", "first time as this account". No regular expressions over user data, no code in rules, so a rule cannot be made slow or hostile. A rule pack has a version, shown on the Findings tab.

**Starter patterns (each only if SYNTRAC records what it needs):**
| Pattern | Data used | Notes |
|---|---|---|
| A system program name running from the wrong folder (svchost, lsass, csrss, services, winlogon, explorer, taskhostw ... outside System32 or the Windows folder), or a name one letter away from one (svch0st, scvhost) | executables path, identity | T1036.005, T1036.004. Strong and quiet |
| An unsigned program (or one with no company) running from Temp, Downloads, a user's AppData, Public or the root of ProgramData | path, identity | T1204, T1036. Quiet once known products exist |
| A start entry (service, task, Run key, Startup file) whose target is unsigned, or lives in a user-writable folder | launch records, identity | T1547.001, T1053.005, T1543.003 |
| A double extension or a document name ending in an executable one (invoice.pdf.exe), or a name with direction-override characters | path | T1036.007, T1036.002 |
| Script and download helpers (powershell, wscript, cscript, mshta, regsvr32, rundll32, certutil, bitsadmin, msiexec) using the network for the FIRST time, or from a new parent | rollups; processes (parent, 30 days raw) | T1218, T1105, T1059. Only "first time", because each also has normal uses |
| An office or browser program starting a command shell or a script host | processes (parent, command line, 30 days raw) | T1566, T1059. Needs the raw rows, so it can only look back 30 days |
| Regular, clock-like connections from one program to one destination (a beacon): at least 10 connections whose gaps vary by under 10% | raw flows (30 days) | T1071. Gated: the program is new, unsigned or unknown, and the destination is new; the backtest decides if it is usable at all |
| Dual-use tools that appear: remote access (AnyDesk, TeamViewer, RustDesk, ScreenConnect ...), tunnels (ngrok, cloudflared, frp, chisel), bulk copy to the cloud (rclone) | name, signer, company | T1219, T1572, T1567. "Commonly used by attackers and by administrators"; unsigned or in a user-writable folder is higher. Named so the user can confirm in one click, like Acme |
| A hash from a list the USER imports (F5c) | SHA-256 in identity | The only route to the tier "confirmed". A file the user downloads and imports by hand (for example a public hash list), never fetched by SYNTRAC; its source and licence are the user's choice, shown with each match |

**Honest limits:** names, folders and signers are weak evidence on their own (anyone can name a file anything, or sign with a stolen certificate), and a patient program that avoids every pattern will not match. The value is catching the careless majority and giving the user a short, explained list. Every pattern states its likely harmless explanation. Patterns that need raw processes or flows see only the last 30 days.

**Slices:** F5a the pattern engine and the path/name/signature/start-entry patterns (everything from tables SYNTRAC already keeps); F5b parent-child and first-network-use patterns; F5c the hash-list import and the beacon pattern (the beacon only after the backtest). Tests first: each pattern in a table-driven test (matches; harmless look-alike does not; covered by an expectation; Known product does not match); the vocabulary parser (unknown condition is refused at build time); the name-distance function; the backtest prints how many of today's programs each pattern matches, and the list is read by the user before anything is enabled (`patterns_enabled = false` until then).

## Slice F6: a tighter "whole folder" (approved 2026-11-17; BUILT 2026-11-17, see aiChangeLog/phase-F6.md)
**Problem.** "Always expected for the whole folder" (and "Mark as expected" on the review screen) covers every FUTURE `new_program` finding below a folder. For a folder an ordinary program can write to, that lets a rogue program copy itself in and never be called new. Other kinds (start entries, changed files, network owners, usage, every pattern) are separate kinds and are still raised; only "this is a new program" is silenced.

**Rule.** A folder is **protected** when it is under `Windows` or `Program Files` / `Program Files (x86)` ON THE WINDOWS DRIVE and not inside one of a short, fixed list of folders ordinary users can write to anyway (`Windows\Temp`, `Windows\Tasks`, `Windows\Tracing`, `System32\Tasks`, `SysWOW64\Tasks`, `System32\spool\drivers\color`, `Registration\CRMLog`, `Debug\WIA`, `...\MachineKeys` and the like; checked with read-only `icacls` on a real machine). Everything else (another drive, ProgramData, a profile, Temp, a network share) is **writable**. The check reads the path text only; an application's own writable subfolder inside `Program Files` (a log folder) cannot be known and is a documented residual.
1. A whole-folder expectation (`folder:`) can only be CREATED for a protected folder: by the Findings button and by the review screen. The service refuses otherwise, whatever the client sends.
2. MATCHING: a `folder:` expectation whose root is protected covers a program only if the program's own path is protected too (so `folder:c:\windows` no longer covers `Windows\Temp\x.exe`).
3. Review screen, writable group: the button becomes "Mark these N programs as expected". It stores one expectation per program of that group, exactly those the screen showed (seen before the switch-on, no known product, no expectation), and refuses the whole request if there are more than 500.
4. Expectations that already exist for writable folders are kept and still honoured; the list "What you told SYNTRAC is expected" marks each with a warning and a one-click remove. Nothing is deleted or switched off by the build.
5. **Build folder (the one deliberate exception).** From a `new_program` finding in a writable folder the user may choose "Expect new programs in this build folder". It stores `build:<folder>`, covers ONLY the `new_program` kind, is never allowed in Temp (subfolders included), Downloads, Desktop, Documents, a profile root, a drive root or a network share, is never created from the review screen, and every program it hides is still recorded and counted in the Findings digest ("N new programs in your build folders in the last day").
Tests first: the protection rule on a table of paths, creation refused, matching narrowed, the review batch (exactly the shown set, cap, refusal), the build-folder rules, the digest count, the contract suites unchanged (no schema change). A backtest on a copy of the live data counts how many programs that are suppressed today the matching change would raise, and that number goes in the change log.

## Slice G: GPU use per program (approved 2026-11-20; the user wants BOTH G1 and G2 ready now, and the simple "busiest engine across all adapters" figure; G1 and G2 BUILT, see aiChangeLog/phase-G1.md and phase-G2.md)
**Problem.** SYNTRAC records CPU, memory and network per program but nothing about the GPU. A rogue program (a miner, a password cracker) can do its work on the GPU and look idle on the CPU. It would also fall into the "others" tail, because the per-sample top list is chosen by CPU.

**Data source (checked read-only on the user's machine 2026-11-20).** The Windows performance counters `GPU Engine(*)\Utilization Percentage` and `GPU Process Memory(*)\Dedicated Usage` answer per process: 1,154 engine instances and 77 memory instances were present on a machine with three adapters. Each instance name carries the process id, the adapter, the engine number and the engine type (3D, Compute, Copy, VideoDecode ...). `sysinfo` has nothing for this; the `windows` crate already used gets one more feature flag (`Win32_System_Performance`), so no new package. A machine, driver or virtual machine without the counters is recorded as "not available", never as 0.

### G1: capture (schema v16, additive)
- **Definition (one unit, written in the code and the docs).** A process's GPU figure is the percentage of its BUSIEST ENGINE, the way Task Manager shows it: instances of one process that are the same engine (several contexts) are added, then the highest engine over ALL adapters is taken. It is a share of one engine, NOT of "the whole machine", so it is never divided by the core count. GPU memory is the process's dedicated GPU memory, summed over adapters (shared system memory is not counted).
- **Core.** `ProcessMetric` gets `gpu_percent: f32` and `gpu_memory_bytes: u64`; `SystemMetrics` gets `gpu_percent: Option<f32>` (None = not available); `OtherProcesses` gets `gpu_percent` (the largest single value in the tail) and `gpu_memory_bytes` (the sum). A pure `parse_gpu_instance(name)` and a pure `gpu_by_process(rows)` turn counter rows into per-process figures. `build_sample` takes the GPU figures as an input and lists the UNION of the top N by CPU and the top 5 by GPU (GPU at or above 1%), so a program heavy on the GPU and light on the CPU is listed by name.
- **Ports.** A `GpuSource` trait (returns the counter rows or "not available") with a fake for tests; the Windows adapter (`gpu_counters.rs`) reads the counters; `SysinfoMetricsSource` receives it by injection. A service switch `gpu_metrics_enabled` (default true; capture is passive and local). **Cost check first:** a read-only example measures one wildcard read on this machine; if it costs more than about 5% of one core at the 5-second cadence, the GPU is read every third sample and the value carried between reads, and that decision goes in the change log.
- **Store.** Migration 16, additive `ALTER TABLE ... ADD COLUMN` with defaults: `process_metrics` (gpu_percent, gpu_memory), `system_metrics` (gpu_percent NULL when not available, others_gpu_percent, others_gpu_memory), `rollup_process_hour` (gpu_avg, gpu_peak, gpu_memory_peak), `rollup_system_hour` (gpu_avg, gpu_max). Hours already rolled up keep 0, which the detector reads as "no GPU data" (an inactive hour). The rollup build stays deterministic (same fixed order of sums as CPU); the migration test checks that a v15 database keeps all its data.
- **App.** Programs history and Program detail get "GPU (peak)" and "GPU memory (peak)", sortable like the other columns; the overview shows a system GPU line only when the data is available. No new screen.
- **Tests first.** Instance-name parsing on a table of real-looking names (including several contexts of one engine, an adapter id, a name that does not parse); per-process figures (busiest engine, memory sum, two adapters, a process that disappears); `build_sample` (the union list, the tail, "not available"); the store contract suites on both stores (write, read back, rollup); the v16 migration test; the fake source in a collector test; the app views and the sort.

### G2: detection (no schema change; on by the same switches as before)
- **Usage rule (`usage.rs`).** Two new metrics, GPU (the hour's average) and GPU memory (the hour's peak), judged exactly like CPU and memory: against the program's OWN earlier active hours, above `max(3 x p95, 1.5 x highest)`, over a floor (GPU 20% of an engine, memory 500 MB above the highest peak), sustained for the last two hours. The same expectation ceiling and the same "hours already flagged are left out" apply. **Honest limit:** a program needs 48 active GPU hours before it is judged, and a brand-new miner has none, so this rule mostly catches a KNOWN program that suddenly computes (a browser, an updater, a service). The next rule covers the new one.
- **New pattern condition `sustained_gpu = { percent, hours }` (pack 2026.11.3).** The program's hourly GPU average was at least `percent` in each of the last `hours` completed hours. It needs no history, so it can judge a new program. One pattern uses it: **"An unsigned program in a user-writable folder keeps the GPU busy"** (signature unsigned/untrusted/altered, location user_profile/temporary/program_data/network, 30% for 3 hours in a row, tier unusual and NOT lifted: unsigned in a writable folder is already the condition, so a lift would make every match suspicious; see phase-G2). Its harmless explanation is written in the pattern: games, renderers, local AI tools and unsigned tools you built yourself. The vocabulary stays closed: an unknown condition still stops the pack from loading.
- **Reads.** `ProcessHourRow` gets the two GPU values; the pattern reuses `UsageRepository` (no new port), under its contract suite on both stores.
- **Tests first.** Usage: a steady GPU user is silent, a sudden jump raises one finding with the numbers in the sentence, a floor, one hour is not enough, a flagged spell stays out of the baseline, a zero-history program is not judged. Pattern: the parser accepts `sustained_gpu` and refuses a bad value; a synthetic three-hour miner series matches; a signed program, a short burst and a covered (expected) program do not; the pack version is shown.
- **Backtest.** `rehearse_detect` gets a GPU section. Today's data has no GPU history, so it says so; the G2 tests use synthetic series, which is what "ready now, useful later" means. After about two weeks of capture the section is run again on a copy and read by the user before anything is relied on. The user runs local AI on the GPU, so that program is expected to match once and be marked expected.

**Order.** G1 (measure, then tests, then code, one commit, one `verify.ps1`), then G2 (the same). A service reinstall and an app rebuild are needed together for G1 (new schema, new pipe fields). No new dependency, no network.

**Limits.** In-browser mining (WebGL or WebGPU) is attributed to the browser, so it shows as "the browser used the GPU more than usual". A GPU in a mode the counters do not cover shows nothing. Per-adapter temperature, power and clock speed are out of scope. Utilisation is what the driver reports for each engine; a very short burst between two samples can be missed.


## Slice T: tray helper (approved 2026-11-20 with the single-instance plugin; T1 and T2 BUILT, see aiChangeLog/phase-T1.md and phase-T2.md)
**Today.** Toasts are planned in the web page (`planToasts`, `useToasts`, fed by the findings poll in `App.tsx`) and the on/off switch lives in `localStorage`. Closing the window ends the process, so alerts stop with it. A second launch opens a second app.

**Options.** (A) Keep the window hidden and let the page keep polling: smallest, but a whole web view stays resident (a hundred MB or more) and alerts depend on a hidden page's timers. (B) The SAME program keeps running with NO window, and a small background watcher in Rust sends the toasts. (C) A separate helper program: a second thing to install, update and keep in step. (D) The service sends the toasts: impossible, a SYSTEM service has no desktop to show them on. **Recommendation: B**, in two slices.

### T1: tray, close-to-tray, alerts without a window
- A tray icon (Tauri's `tray-icon` feature; its packages are already in the lock file, a lock diff will confirm there is nothing new). Menu: Open SYNTRAC, Findings (N open), Notifications on/off, Quit. Left click opens the window. Tooltip: "SYNTRAC: N open findings" or "SYNTRAC: the collector is not running".
- Closing the window DESTROYS it (the web view's memory is freed) and the program keeps running in the tray; Open creates it again. Only Quit ends the program.
- **A watcher in Rust** reads the open findings from the database every 30 seconds (the same view the Findings tab uses) and sends the toasts through the notification plugin's Rust side. `planToasts` is ported to Rust with the same rules and the same tests (one toast for each new suspicious finding, at most three; unusual ones as one summary; the digest never). The page stops sending toasts, so there is exactly one sender.
- **Findings raised while the program was not running** are announced once at the next start, as a summary: the last announced finding id is kept in a small settings file, so a 3 a.m. finding is not lost. The very first run ever announces nothing (what is open is not news).
- The Notifications switch moves from `localStorage` to that settings file (`%APPDATA%\SYNTRAC\app.json`; a missing or damaged file means the defaults), and the sidebar button and the tray item both use it.
- **One instance only**: a second launch opens the window of the running one. Recommended with the official `tauri-plugin-single-instance` (small); the alternative is a named mutex written by hand.
- Tests first: the toast plan (the existing cases), the watcher's decision (first run, announce only ids above the last announced, off switch, a cap), the tray menu and tooltip text, the settings file (round trip, damaged file). The window and tray glue is checked by hand with a short checklist in the change log.

### T2: start with Windows (a separate slice because it changes the machine)
- A "Start with Windows" item in the tray menu, OFF until you turn it on. It writes one value under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` (no administrator rights) that starts the program with `--tray` (no window); turning it off deletes that value. Written through a small trait with a fake for tests (the real one is a few lines over the registry).

**Limits.** A toast from a program that is not installed through an installer may show under another name, and clicking it may not open SYNTRAC (the notification plugin offers no click action on Windows): the tray icon is the way in. If the program is killed or the PC is off, nothing is announced until the next start (then the summary above). Toasts say "unusual" and "suspicious", never "malicious".
**Out of scope.** Toast buttons, sound, a tray program that outlives the app, mail or phone delivery.

## Slice Q: a quiet start on a new machine (approved 2026-11-29; BUILT, see aiChangeLog/phase-Q-quiet-start.md; schema v17)
**Problem.** On a new laptop the first 31 hours raised 164 findings, none suspicious. Detection started counting "new" before it had
seen the machine, Windows renames per-user services at each sign-in, and programs were judged before their files were read.

- **Per-user services** (Windows' own mark, `SERVICE_USERSERVICE_INSTANCE`) are recorded under the name without the session suffix.
  Earlier suffixed entries of the same program are folded into it and their open findings resolved.
- **Microsoft's own programs, by evidence** (`windows_component.rs`): no `new_program` finding for a valid signature by a listed
  Microsoft signer whose chain ends at a Microsoft root, in a protected folder of the Windows drive. No list of files or hashes:
  Windows' signatures and catalogs are that knowledge. No other kind of finding is affected.
- **Wait for the file** to be read before judging a new program, at most one hour.
- **First-day baseline:** for 24 hours from the first switch-on, merely unusual `new_program`, `new_start_entry`, `new_account` and
  `new_owner` candidates are held back; suspicious ones are raised at once. This amends D1. An existing install switched on less than
  a week before the upgrade gets it too.
- **Never silent:** held candidates are counted (stored with the detection state, shown on the Findings screen), and an open finding
  that is now held back is resolved, unless the user ever decided about it.

**Follow-up in 0.8.1 (2026-11-30), found on the first real upgrade.**
- A sweep of the start entries records and folds per-user service names in ONE transaction that takes the write lock at its start.
  In 0.8.0 the fold was a second step; it failed with "database is locked" while another worker was writing, and a detection run
  in between raised 24 services as new that nothing would then close.
- **Ended start entry findings close** (`start_entry_end.rs`): an open, merely unusual `new_start_entry` finding the user never
  decided about is resolved when its entry was there at switch-on, dates from the first day, or is gone. Suspicious findings and
  gone RunOnce entries stay open.

## Backtest before anything is switched on (applies to F2, F3, F4 and F5)
`crates/syntrac-store/examples/rehearse_detect.rs`: on a COPY of the real database, replays the last 30 days hour by hour through the same pure rules and prints how many findings each rule would have raised, the noisiest programs, and a sample of the sentences. Thresholds are tuned from this before the detect worker is enabled by default (`detect_enabled = false` until the user has read the backtest).

## Out of scope here
Threat-intel lists, YAML rule files, alert rules over command lines or parents (Phase 3 proper), the LLM "Investigate" button (Phase 4), a tray helper (WANTED LATER: see decision 8), mail or phone delivery, and any use of the network.

## Honest limits
- A rogue program that behaves normally for a week becomes part of the baseline: that is why the review screen and the "new start entry" and "changed file" rules matter more than usage statistics.
- A finding is evidence, never a verdict. "Expected" means "the user said so", and the screen shows who said it and when.
- If the service is stopped, nothing is detected; the existing "collector offline" banner stays the signal for that.

## Order and size
S1 (small) -> N1, N2 (small each) -> F1 (largest: schema, ports, pipe, tab) -> F2 -> backtest -> F3 -> F4 -> F5 (after its own approval). Each slice ends with `verify.ps1` green, a rehearsal on a copy of the live data, a change log in `aiChangeLog/`, doc updates, and a commit. Push in batches.

## Decisions taken (2026-11-16)
1. S1, N1, N2 and F1 to F4 approved as written.
2. Reverse DNS (N3): documented, not implemented.
3. D4: a toast while the app runs is enough; no tray helper.
4. D1: approved as written (no silent wait; new things count after switch-on; review screen; the backtest decides).
5. F5 (known patterns): approved as written 2026-11-17. F5a built (the pattern engine and the name, path, signature and start-entry patterns; off until `patterns_enabled = true`). The user named no tools they use, so nothing is pre-expected. F5b built 2026-11-17 (started-by and first-network-use patterns; no command lines are stored and the process rows last 14 days, so those plan lines were narrowed). F5c (hash list, beaconing) was skipped by the user on 2026-11-17 because they have no hash source; F5 is complete as built.
6. F6 (tighter whole-folder scope) approved 2026-11-17 with: existing writable-folder expectations KEPT but flagged (1A), and an explicit, narrow "build folder" exception for developer folders (2B).
7. Slice G (GPU use per program) approved 2026-11-20 as written: G1 and G2 both built now, even though there is no GPU history yet; the figure is the busiest engine across all adapters; capture on by default (`gpu_metrics_enabled`).
8. Tray helper: the user wants one at some point (2026-11-20): close the main window, keep a quick way to open it, and still get the alert popups. This reverses decision 3 (toasts while the app runs) for the FUTURE; it is NOT part of slice G and needs its own plan (a small always-running helper, a service-or-app choice, autostart, and what happens to toasts when the window is closed).
9. Slice L1 (live GPU views) approved 2026-11-20 and built: a GPU line on the Overview chart (only when there are readings), a "GPU now" fact, and a "Who is using the GPU" card from the new `gpu_breakdown` query; see `aiChangeLog/phase-L1.md`. App rebuild only (no schema change, no reinstall). The Processes screen is unchanged (it has no live numbers at all).
10. Slice T (tray helper): T1 approved 2026-11-20 with the official `tauri-plugin-single-instance`; built the same day (`aiChangeLog/phase-T1.md`). T2 (start with Windows, off until switched on) follows after the user has used T1.
11. Slice T2 (start with Windows) built 2026-11-20 after the user had tried T1 (`aiChangeLog/phase-T2.md`): a tray menu check mark, off until switched on, one value in the user's own Run key that starts the program with `--tray` (no window). The alerts plan, with slices S, N, F, G, L and T, is now complete.
12. Slice Q (quiet start) approved 2026-11-29: all four changes, with a 24-hour first-day baseline. This amends decision 4 / D1 ("no silent wait"): the wait is not silent, because what it holds back is counted and its programs are listed in the review.
13. Closing ended start entry findings approved 2026-11-30 (the fix for the findings left by the first upgrade, and the five older leftovers).
