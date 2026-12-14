# G04 — subject workflow engine
Rust owns strict typed workflow IR and deterministic bounded virtual execution. This is a host simulation, not physical authorization, native runtime, a wall-clock scheduler or an arbitrary script runner. No SSH, disk or network side effects in the execution engine.

## Semantics
Task × subject slots; attempt history retained, final result only after retry exhaustion. Separate technical status (success, failed, timeout, unknown) and semantic result (positive, negative, neutral, no_match, unknown). Non-success requires unknown semantics. Missing attribute is unknown, not false. Select all, explicit IDs or kind. A dependency is an AND join on terminal executed results of the same subject; selected status and optional semantic must match. Non-selected and condition-blocked slots are explicit final dispositions, not fabricated attempts. No global barrier; ready downstream actions preferred. Conditions compare declared attributes, not measured integrity. Cycles, unknown dependencies, duplicate identifiers and invalid fields rejected before execution. No script action, no live adapter.

Virtual time advances to the next completion; simultaneous completions committed in deterministic slot order, then eligible tasks scheduled. Maximum 16 virtual workers, 256 subjects, 32 tasks, 2048 slots, 3 attempts per slot, 60s per modeled action. Only simulated failed/timeout outcomes retry; future real effectful actions require idempotency/reconciliation, not blind retry. Exact timeout boundary accepted, duration beyond it yields timeout/unknown. Zero-duration events allowed. No real-time latency or WCET claim.

Append-only logical event sequence uses extracted generic Rust audit primitives. Attempt digest hashes typed serialized attempt with empty digest field plus run ID and workflow digest; report digest hashes typed serialized report with empty report digest. These are reproducibility checks, not signatures or tamper-resistant storage. No durable external journal or resume yet. Source snapshot digest is optional, supplied by caller, not proof of identity or authorization. Run identity scoped to one invocation.

## Usage
```sh
cargo run -p aegis-core -- simulate-workflow examples/subject-workflow.json
```
Studio Workflow Lab: load demo/import JSON or use declared topology subjects, simulate, inspect per-subject outcomes and journal, export report. JSON is the typed IR; graphical task/condition editing and textual language compiler belong to G05. Virtual concurrency does not execute OS threads or QNX actions; G06 must qualify native mediation separately. No production/clinical use.

Qualification: independent assertions cover the 97/2/1 subject distribution, no-match filtering, same-subject AND joins, early reactive branch before another subject completes, retries, deadlines, unknown conditions, invalid and cyclic IR, deterministic output and source digest binding. Chromium exercises declared-subject import, simulation, report download and rejection of invalid input through the real local API.
