# Offline evidence explorers

**Modified for SENTINELIS Runtime Atlas.** The integration link and instructions below use the bundled module. Run these commands from `modules/deadline-inspector/`. The upstream record describes the imported files before these documentation changes.

Two working, read-only browser pages are included. Neither requires a
framework, SDK, server, internet connection, account, telemetry or CDN.

## 1. IPC event explorer

Generate a server-focused IPC JSON using Rust:

```bash
cargo run -p di-cli -- ipc-export baseline.trace.txt 1789976 ipc-evidence.json
```

Open `ui/index.html`, choose the JSON and inspect all observed exchanges,
their kernel latencies, outcome states, quality flags and original trace line
references.

## 2. Per-cycle and scheduler evidence viewer

Generate cycle-association JSON from an application CSV and the corresponding
kernel trace:

```bash
cargo run -p di-cli -- cycle-match baseline.csv baseline.trace.txt 1789976 cycle-links.json
```

Open **`ui/cycle-viewer.html`** and choose `cycle-links.json`.

This viewer presents application wake-up lag, synchronous call duration and
deadline misses, alongside kernel IPC timing and source-line references.
With complete QNX THREAD traces, each cycle also carries an observed
server state breakdown: RUNNING, READY, BLOCKED and explicitly UNOBSERVED
time, plus linked QNX transition source lines. Selecting a cycle opens a
colored state timeline and the underlying event references.
It prominently labels the association **unverified sequence candidate** when
no independent cycle identity marker is present.

For a future QNX acquisition that includes directly recorded
`ClockCycles()` brackets:

```bash
cargo run -p di-cli -- cycle-match baseline.csv baseline.trace.txt 1789976 cycle-links.json baseline.anchors.csv
```

In that mode the viewer labels the identity as **ClockCycles-bracketed**;
ClockCycles instrumentation was validated with two complete real QNX 8 captures on 19 November 2026.

The second viewer does **not** prove successful reply delivery, a particular
deadline miss's root cause, WCET, or independent absolute clock synchronization.

## 3. Accessible, paged kernel timeline and offline reports

Open **`ui/workbench.html`**, select **two ClockCycles-bracketed** `di cycle-match`
JSON files, and inspect the kernel-only timeline for a specific cycle.
The view refuses incompatible relative deadlines and unanchored identities.
Application and kernel clocks are *not* assumed to share an absolute origin.
CPU state transitions are shown only where observed; clock-IST overlap is
nonadditive and **not** an asserted cause of lateness.

The workbench renders at most **40 table rows per page**, supports keyboard
focus, arrow navigation, searching cycle/source references, and responsive
two-lane state timelines. It can export a JSON/CSV aggregate or a printable
standalone HTML report; these exports deliberately contain **no raw trace
lines, PIDs, rcvids or individual cycles**. The local screen does show the
source evidence for the selected cycle.

[Studio integration and export walkthrough](../../../docs/DEADLINE-INSPECTOR.md).

## Tests

```bash
node --test tests/ui/*.test.js
```

All viewers render imported data using DOM text nodes, not unsafe imported
HTML. Files stay local to the browser. The initial UI is a focused
evidence-exploration interface; a full multi-thread scheduler timeline,
persistent run index and drag-and-drop session management remain planned.
