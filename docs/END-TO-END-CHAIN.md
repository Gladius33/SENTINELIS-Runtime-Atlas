# End-to-end timing: isolated three-stage lab

This addition is separate from the existing IPC evidence and industrial simulator. Existing DI timing CSVs contain planned/started/finished timestamps and ClockCycles-bracketed IPC evidence; they do not contain a three-stage event identity. The new trace preserves the same monotonic timestamp approach but adds per-stage correlation and a declared chain. Runtime Atlas uses the three existing conveyor node IDs; the timing edges are explicitly declared for this experiment, not inferred physical connections. The analyzer is identical in both projects, aside from module exports.

## Synthetic acceptance

Reference: sensor publishes at 15 ms, controller and actuator each take 20 ms, total 55 ms; global deadline 100 ms. Delayed sensor: publishes at 75 ms, downstream each take 20 ms, total 115 ms; first observed violation sensor, downstream local status on_time. Missing correlation and mismatched clocks: indeterminate. Transport gaps are measured separately; if no local violation is observed no first-delay node is asserted. Equality at a deadline is accepted. No claim of causality, WCET, kernel enforcement or physical effect.

## Native collection from the repository root

With a licensed QNX 8 SDK sourced, compile:
```sh
qcc -Vgcc_ntox86_64 -std=c11 -O2 -Wall -Wextra -Werror modules/deadline-inspector/qnx/chain-probe/chain_probe.c -o chain-probe
```
Transfer the executable using your existing authorized lab SSH method. On the QNX 8 guest, run `./chain-probe baseline` and `./chain-probe late`, saving stdout as separate JSON traces. The executable creates three logical stages in a single process, with two worker threads and real pipe handoffs. Actual monotonic timestamps are taken at receipt and completion; sleep is synthetic work, not physical actuation. Verify guest version separately. The sensor's expected release is scheduled 20 ms ahead on CLOCK_MONOTONIC, using absolute sleep as in the existing deadline probe. Publication is timestamped immediately before the pipe write; transfer and receive scheduling are measured separately. No external physical event is present. Clock-domain labels express the instrumented run's declared domain; imports cannot authenticate clock provenance. Actual OS scheduling can change outcomes; never force PASS. Use a copy of the real trace with a removed correlation field as a deliberately damaged offline test (label it as such). No kernel trace matching is claimed for this new probe.

## Review
In Deadline Inspector open chain-viewer.html (link in workbench), or in SENTINELIS Runtime Atlas open End-to-end timing. Load the synthetic reference, delayed and indeterminate fixtures, then import the two measured application traces. Local analysis, no uploads. Record global duration, local durations, publication delay, handoff/release gaps and first observed violation. The graph arrows describe the declared event flow. Downstream annotations are temporal context, not independently established causality. See the [recorded guest results](../README.md#evidence-and-limits). Report a new run only after collecting its traces. No hardware control or policy changes.
