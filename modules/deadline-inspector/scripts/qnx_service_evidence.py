#!/usr/bin/env python3
"""Conservative, source-linked observation of unmodified QNX service threads.

Input: QNX SDP 8 `traceprinter` decoded text and optional *ClockCycles-anchored*
`di cycle-match` JSON for the matching trace. No QNX SDK is required here.
This is a kernel-scheduler *overlap* study, not a cause of deadline lateness.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import sys
import tempfile
from collections import defaultdict
from dataclasses import dataclass
from pathlib import Path

EVENT = re.compile(r"^t:0x([0-9a-fA-F]+)\s+CPU:(\d+)\s+(\S+)\s*:(\S+)(.*)$")
FIELD = re.compile(r"(?:^|\s)([A-Za-z_][\w-]*):([^\s]+)")
BUFFER = re.compile(r"\bsequence\s*=\s*(\d+)\b")
MAX_EXAMPLES = 12


class InvalidEvidence(ValueError):
    pass


@dataclass(frozen=True)
class Event:
    tick: int
    cpu: int
    group: str
    kind: str
    fields: dict[str, str]
    line: int

    def numeric(self, field: str) -> int | None:
        value = self.fields.get(field)
        if value is None:
            return None
        try:
            return int(value, 0) if value.lower().startswith("0x") else int(value)
        except ValueError:
            return None


def decode(path: Path):
    """Parse one complete traceprinter dump and explicitly qualify visibility."""
    clock = cpus = None
    events: list[Event] = []
    pending = None
    buffers = defaultdict(list)
    issues = []
    source_lines = 0
    # Bind continuation fields to their own event; do not confuse names of threads
    # with executable names reported by PROCESS:PROCCREATE_NAME.
    for number, raw in enumerate(path.read_text(encoding="utf-8", errors="replace").splitlines(), 1):
        source_lines = number
        stripped = raw.strip()
        if "TRACE_CYCLES_PER_SEC::" in stripped:
            try:
                hz = int(stripped.split("::", 1)[1].strip())
                if hz <= 0 or clock not in (None, hz):
                    issues.append((number, "inconsistent_clock_header"))
                clock = hz
            except ValueError:
                issues.append((number, "invalid_clock_header"))
        if "TRACE_CPU_NUM::" in stripped:
            try:
                count = int(stripped.split("::", 1)[1].strip())
                if count <= 0 or cpus not in (None, count):
                    issues.append((number, "inconsistent_cpu_header"))
                cpus = count
            except ValueError:
                issues.append((number, "invalid_cpu_header"))
        match = EVENT.match(stripped)
        if match:
            tick = int(match[1], 16)
            cpu = int(match[2])
            fields = dict(FIELD.findall(match[5]))
            pending = Event(tick, cpu, match[3], match[4], fields, number)
            events.append(pending)
            if match[3] == "CONTROL" and match[4] == "BUFFER":
                b = BUFFER.search(match[5]); buffers[cpu].append((int(b[1]), number) if b else (None, number))
                if b is None:
                    issues.append((number, "unparseable_buffer_sequence"))
        elif stripped.startswith("t:0x"):
            issues.append((number, "malformed_event"))
            pending = None
        elif pending is not None and stripped and not stripped.startswith("--") and "::" not in stripped:
            pending.fields.update(FIELD.findall(stripped))
    if not events:
        issues.append((0, "no_events"))
    if clock is None or cpus is None:
        issues.append((0, "missing_clock_or_cpu_header"))
    for event in events:
        if cpus is not None and event.cpu >= cpus:
            issues.append((event.line, "cpu_out_of_range"))
        if event.group == "THREAD" and (event.numeric("pid") is None or event.numeric("tid") is None):
            issues.append((event.line, "missing_thread_identity"))
    # Source records can be interleaved between CPUs; regressions are checked
    # in *file order*, same as the host Rust quality gate.
    for prev, curr in zip(events, events[1:]):
        if curr.tick < prev.tick:
            issues.append((curr.line, "tick_regression"))
    for cpu, seqs in buffers.items():
        for (a, _), (b, line) in zip(seqs, seqs[1:]):
            if a is not None and b is not None and b != a + 1:
                issues.append((line, "noncontiguous_buffer_sequence"))
    if issues:
        raise InvalidEvidence("invalid trace: " + ", ".join(f"line {line} {reason}" for line, reason in issues[:6]))
    names = {}
    for event in events:
        if event.group == "PROCESS" and event.kind == "PROCCREATE_NAME":
            pid = event.numeric("pid")
            name = event.fields.get("name")
            if pid is not None and name:
                exe = name.replace("\\", "/").rsplit("/", 1)[-1]
                # A re-used PID with different names would be ambiguous.
                if pid in names and names[pid] != exe:
                    # A PID can be recycled for unrelated processes elsewhere
                    # in a long trace; only selected-service aliases matter.
                    names[pid] = "<pid-reused>"
                elif names.get(pid) != "<pid-reused>":
                    names[pid] = exe
    if not buffers:
        continuity = "not_verifiable_no_buffer_records"
    elif any(cpu not in buffers for cpu in range(cpus)):
        continuity = "not_verifiable_missing_cpu_buffers"
    elif any(len(buffers[cpu]) < 2 for cpu in range(cpus)):
        continuity = "not_verifiable_single_buffer_per_cpu"
    else:
        continuity = "observed_sequence_no_gaps"
    quality = {"event_count": len(events), "source_lines": source_lines,
               "kernel_clock_hz": clock, "cpu_count": cpus,
               "buffer_records": sum(map(len, buffers.values())),
               "buffer_count_by_cpu": {str(c): len(buffers[c]) for c in range(cpus)},
               "buffer_continuity": continuity,
               "capture_start_end_complete": False,
               "raw_trace_sha256": hashlib.sha256(path.read_bytes()).hexdigest()}
    return events, names, quality


def bounded_running(events: list[Event], names: dict[int, str], selected: set[str]):
    """Run windows: THREAD:THRUNNING→next THREAD transition for same PID/TID.

    Only retain same CPU and strictly increasing ticks. The interval is an
    observation of logged RUNNING state; unknown prior state is not filled.
    """
    threads = defaultdict(list)
    for e in events:
        if e.group == "THREAD" and e.kind.startswith("TH") and names.get(e.numeric("pid")) in selected:
            threads[(e.numeric("pid"), e.numeric("tid"))].append(e)
    intervals = []
    uncertain = defaultdict(int)
    for (pid, tid), changes in threads.items():
        changes.sort(key=lambda e: (e.tick, e.line))
        for idx, e in enumerate(changes):
            if e.kind != "THRUNNING":
                continue
            if idx + 1 == len(changes):
                uncertain["unbounded_running_starts"] += 1
                continue
            stop = changes[idx + 1]
            if stop.tick <= e.tick:
                uncertain["non_positive_window"] += 1
                continue
            if stop.cpu != e.cpu:
                uncertain["cpu_changed_between_thread_states"] += 1
                continue
            intervals.append({"service": names[pid], "pid": pid, "tid": tid, "cpu": e.cpu,
                              "from_ticks": e.tick, "to_ticks": stop.tick,
                              "run_source_line": e.line, "end_source_line": stop.line,
                              "end_state": stop.kind})
    intervals.sort(key=lambda s: (s["from_ticks"], s["run_source_line"]))
    return intervals, dict(uncertain)


def trusted_ready_cycles(path: Path, *, frequency: int, server_pid: int | None = None):
    data = json.loads(path.read_text(encoding="utf-8"))
    if data.get("schema") != "deadline-inspector.qnx-cycle-association.v1":
        raise InvalidEvidence("incorrect cycle association schema")
    if data.get("method") != "clockcycles_bracketed_identity" or data.get("instrumented_cycle_identity") is not True:
        raise InvalidEvidence("unanchored cycle identity cannot support service overlap attribution")
    if data.get("deadline_causality_proven") is not False or data.get("reply_delivery_proven") is not False:
        raise InvalidEvidence("unsupported causal or delivery assertion")
    if data.get("kernel_clock_hz") != frequency:
        raise InvalidEvidence("ClockCycles and trace frequency disagree")
    if server_pid is not None and data.get("server_pid") != server_pid:
        raise InvalidEvidence("mismatched server PID")
    if data.get("parser_warnings_global") != 0 or data.get("ipc_warnings_global") != 0:
        raise InvalidEvidence("associated trace has parser/IPC warnings")
    quality = data.get("trace_quality")
    if quality and not quality.get("association_eligible", False):
        raise InvalidEvidence("associated cycle file records rejected quality")
    cycles = data.get("cycles")
    if not isinstance(cycles, list) or not cycles:
        raise InvalidEvidence("no instrumented cycles")
    windows = []
    skipped_unknown_cpu = 0
    seen_cycles = set()
    for cycle in cycles:
        cycle_id = cycle.get("cycle")
        if not isinstance(cycle_id, int) or cycle_id <= 0 or cycle_id in seen_cycles:
            raise InvalidEvidence("missing or duplicate instrumented cycle identity")
        seen_cycles.add(cycle_id)
        sched = cycle.get("server_activity") or {}
        if not sched.get("complete_state_coverage"):
            raise InvalidEvidence("incomplete server scheduling for cycle " + str(cycle.get("cycle")))
        expected_ready = [x for x in sched["intervals"] if x["state"] == "ready"]
        context = sched.get("ready_context", [])
        if len(expected_ready) != len(context):
            raise InvalidEvidence("READY context is missing or incomplete")
        for e, c in zip(expected_ready, context):
            if c["from_ticks"] != e["from_ticks"] or c["to_ticks"] != e["to_ticks"]:
                raise InvalidEvidence("READY intervals do not match source states")
            if c.get("candidate_cpu") is None:
                skipped_unknown_cpu += 1
                continue  # no safe CPU attribution possible
            if c["causality_proven"] is not False:
                raise InvalidEvidence("unwarranted causal claim in READY context")
            windows.append({"cycle": cycle["cycle"], "cpu": c["candidate_cpu"],
                            "from_ticks": c["from_ticks"], "to_ticks": c["to_ticks"],
                            "state_source_line": c.get("state_transition_source_line")})
    return windows, len(cycles), skipped_unknown_cpu


def intersect_intervals(a: int, b: int, clips):
    # Union clipped intervals, to avoid double counting two threads in one CPU.
    spans = sorted((max(a, c["from_ticks"]), min(b, c["to_ticks"])) for c in clips
                   if c["from_ticks"] < b and c["to_ticks"] > a)
    spans = [(s, e) for s, e in spans if s < e]
    merged = []
    for s, e in spans:
        if merged and s <= merged[-1][1]:
            merged[-1] = (merged[-1][0], max(merged[-1][1], e))
        else:
            merged.append((s, e))
    return sum(e-s for s, e in merged)


def analyze(trace: Path, cycles: Path, services: list[str], server_pid: int | None = None):
    if not services or len(services) != len(set(services)) or any(not x or "/" in x for x in services):
        raise InvalidEvidence("--services must list distinct executable basenames")
    events, names, quality = decode(trace)
    selected = set(services)
    # Fail closed if any requested service identity shares a PID with a
    # different process name within this trace (PID reuse).
    identities = defaultdict(set)
    for e in events:
        if e.group == "PROCESS" and e.kind == "PROCCREATE_NAME":
            pid, name = e.numeric("pid"), e.fields.get("name")
            if pid is not None and name:
                identities[pid].add(name.replace("\\", "/").rsplit("/", 1)[-1])
    ambiguous = [pid for pid, values in identities.items() if len(values) > 1 and values & selected]
    if ambiguous:
        raise InvalidEvidence(f"requested service PID recycled: {ambiguous}")
    pids = {service: sorted(p for p, n in names.items() if n == service) for service in services}
    if any(not v for v in pids.values()):
        missing = [s for s, v in pids.items() if not v]
        raise InvalidEvidence("service has no PROCESS:PROCCREATE_NAME evidence: " + ", ".join(missing))
    windows, cycles_count, skipped_unknown_cpu = trusted_ready_cycles(
        cycles, frequency=quality["kernel_clock_hz"], server_pid=server_pid)
    clips, uncertain = bounded_running(events, names, selected)
    samples = []
    agg = {service: {"pid_observed": pids[service], "bounded_running_intervals": 0,
                     "bounded_running_ticks": 0, "ready_overlap_ticks": 0,
                     "ready_windows_with_overlap": 0, "source_examples": []} for service in services}
    for clip in clips:
        agg[clip["service"]]["bounded_running_intervals"] += 1
        agg[clip["service"]]["bounded_running_ticks"] += clip["to_ticks"]-clip["from_ticks"]
    # Validate the source-linked READY origin against the *same* decoded
    # trace, rather than accepting arbitrary instrumented JSON from a
    # different run that happens to use the same kernel frequency.
    line_index = {e.line: e for e in events}
    server = server_pid if server_pid is not None else json.loads(cycles.read_text())["server_pid"]
    resumes = defaultdict(list)
    for e in events:
        if e.group == "THREAD" and e.kind == "THRUNNING" and e.numeric("pid") == server:
            resumes[e.tick].append(e)
    migrations = []
    for w in windows:
        origin = line_index.get(w["state_source_line"])
        if (origin is None or origin.group != "THREAD" or origin.kind != "THREADY" or
                origin.numeric("pid") != server or
                origin.tick != w["from_ticks"] or origin.cpu != w["cpu"]):
            raise InvalidEvidence(f"READY origin absent or inconsistent for cycle {w['cycle']}")
        ending = resumes[w["to_ticks"]]
        if not ending:
            raise InvalidEvidence(f"READY end not bounded by recorded server RUNNING: cycle {w['cycle']}")
        if all(e.cpu != w["cpu"] for e in ending):
            migrations.append(w["cycle"])
    for w in windows:
        for service in services:
            intersecting = [c for c in clips if c["service"] == service and c["cpu"] == w["cpu"] and
                            c["from_ticks"] >= w["from_ticks"] and c["from_ticks"] < w["to_ticks"] and
                            c["to_ticks"] > w["from_ticks"]]
            # Intentionally exclude a RUNNING window that began before READY:
            # concurrent overlap could be stale under sparse tracing.
            duration = intersect_intervals(w["from_ticks"], w["to_ticks"], intersecting)
            if duration:
                agg[service]["ready_overlap_ticks"] += duration
                agg[service]["ready_windows_with_overlap"] += 1
                samples.append({"cycle": w["cycle"], "service": service, "cpu": w["cpu"],
                                "ready_source_line": w["state_source_line"],
                                "overlap_ticks": duration, "bounded_intervals": [
                                    {k: c[k] for k in ("pid", "tid", "run_source_line", "end_source_line", "from_ticks", "to_ticks")}
                                    for c in intersecting[:MAX_EXAMPLES]]})
                for c in intersecting:
                    if len(agg[service]["source_examples"]) < MAX_EXAMPLES:
                        agg[service]["source_examples"].append({"cycle": w["cycle"], "cpu": w["cpu"],
                            "ready_line": w["state_source_line"], "run_line": c["run_source_line"],
                            "end_line": c["end_source_line"], "pid": c["pid"], "tid": c["tid"]})
    return {"schema": "deadline-inspector.qnx-service-ready-overlap.v1",
            "scope": "Bounded THREAD:THRUNNING→next THREAD state for named unmodified QNX processes, same CPU; "
                     "include only RUNNING starts within instrumented server READY; interval union.",
            "causal_attribution_proven": False, "reply_delivery_proven": False,
            "full_capture_completeness_proven": False, "trace_quality": quality,
            "instrumented_server_cycles": cycles_count, "ready_windows_checked": len(windows),
            "ready_windows_excluded_unknown_cpu": skipped_unknown_cpu,
            "unbounded_or_cpu_migration_windows": uncertain,
            "server_resumed_on_other_cpu_cycles": sorted(set(migrations)),
            "limitations": ["Service READY overlap does not prove scheduler preemption or missed-deadline cause",
                "Service RUNNING windows beginning before READY are deliberately excluded",
                "Incomplete capture boundaries and unobserved thread states are never filled",
                "Absolute service running time is only a sum of explicitly bounded windows, not CPU utilization"],
            "services": agg, "source_linked_overlaps": samples}


def summarize_run(result):
    hz = result["trace_quality"]["kernel_clock_hz"]
    return {service: {"pid_observed": data["pid_observed"],
             "ready_overlap_ticks": data["ready_overlap_ticks"],
             "ready_overlap_microseconds": round(data["ready_overlap_ticks"] * 1e6 / hz, 6),
             "ready_windows_with_overlap": data["ready_windows_with_overlap"],
             "bounded_running_intervals": data["bounded_running_intervals"]}
            for service, data in result["services"].items()}


def compare(baseline, degraded):
    if set(baseline["services"]) != set(degraded["services"]):
        raise InvalidEvidence("selected services do not match")
    if baseline["trace_quality"]["kernel_clock_hz"] != degraded["trace_quality"]["kernel_clock_hz"]:
        raise InvalidEvidence("run clock frequencies differ; no direct microsecond comparison")
    if baseline["instrumented_server_cycles"] != degraded["instrumented_server_cycles"]:
        raise InvalidEvidence("run cycle counts differ")
    return {"schema": "deadline-inspector.qnx-real-service-comparison.v1",
            "interpretation": "Observational same-CPU bounded service RUNNING overlap with selected server READY; not causal.",
            "causal_attribution_proven": False,
            "cycles_per_run": baseline["instrumented_server_cycles"],
            "baseline": summarize_run(baseline), "degraded": summarize_run(degraded),
            "trace_coverage": {"baseline": baseline["trace_quality"]["buffer_continuity"],
                               "degraded": degraded["trace_quality"]["buffer_continuity"]},
            "limitations": ["No proof of service load equivalence across runs",
                            "No claim that tracelogger or io-sock caused a deadline miss",
                            "Inspect bounded source examples separately; no private full trace in this JSON"]}


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--baseline-trace", type=Path, required=True)
    ap.add_argument("--baseline-cycles", type=Path, required=True)
    ap.add_argument("--degraded-trace", type=Path, required=True)
    ap.add_argument("--degraded-cycles", type=Path, required=True)
    ap.add_argument("--output-prefix", type=Path, required=True)
    ap.add_argument("--services", nargs="+", default=["io-sock", "tracelogger"])
    ap.add_argument("--server-pid", type=int)
    args = ap.parse_args(argv)
    try:
        b = analyze(args.baseline_trace, args.baseline_cycles, args.services, args.server_pid)
        d = analyze(args.degraded_trace, args.degraded_cycles, args.services, args.server_pid)
        report = compare(b, d)
        args.output_prefix.parent.mkdir(parents=True, exist_ok=True)
        # Only aggregate/selected examples go to the *comparison* document;
        # source-linked full per-cycle export is kept separate and local.
        args.output_prefix.with_suffix(".json").write_text(json.dumps(report, indent=2) + "\n")
        local_path = args.output_prefix.with_name(args.output_prefix.name + ".private-details.json")
        # Private source-linked events never enter the public aggregate file.
        # Save them via a restricted temporary file and atomic replacement.
        temporary = None
        try:
            with tempfile.NamedTemporaryFile("w", encoding="utf-8", dir=local_path.parent,
                                             prefix=".qnx-private-", delete=False) as handle:
                temporary = Path(handle.name)
                os.chmod(temporary, 0o600)
                handle.write(json.dumps({"baseline": b, "degraded": d}, indent=2) + "\n")
                handle.flush()
                os.fsync(handle.fileno())
            os.replace(temporary, local_path)
        finally:
            if temporary is not None and temporary.exists():
                temporary.unlink()
        print(json.dumps({"comparison": str(args.output_prefix.with_suffix('.json')),
                          "private_details": str(local_path), "cycles": report["cycles_per_run"]}, indent=2))
    except (InvalidEvidence, OSError, ValueError, KeyError, TypeError) as error:
        print("Service evidence rejected: " + str(error), file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())