#!/usr/bin/env python3
"""Read-only evidence checks for a completed chain-probe campaign. No guest contact."""
import argparse
import hashlib
import json
from pathlib import Path
import re
from statistics import median
import sys

IDS = ["lab:l1-conv-m1-" + key for key in ("presence1", "plc", "drive")]
MODES = ("baseline", "late")
MS = 1_000_000


def require(condition, detail):
    if not condition:
        raise ValueError(detail)


def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def read(path):
    def unique(items):
        require(len(dict(items)) == len(items), f"{path.name}: duplicate JSON key")
        return dict(items)

    return json.loads(path.read_bytes(), object_pairs_hook=unique)


def checked_file(root, name):
    path = (root / name).resolve(strict=True)
    require(path.is_relative_to(root) and path.is_file(), f"unexpected input {name}")
    return path


def verify_sums(root):
    checked = set()
    for line in checked_file(root, "SHA256SUMS").read_text().splitlines():
        match = re.fullmatch(r"([0-9a-f]{64}) [ *](.+)", line)
        require(match, "unexpected checksum format")
        path = checked_file(root, match[2])
        require(path not in checked and sha(path) == match[1], f"checksum mismatch {path.name}")
        checked.add(path)
    require(checked, "empty checksum list")
    return sorted(str(p.relative_to(root)) for p in checked)


def number(n):
    require(type(n) is int and 0 <= n < 2**53, "invalid nanoseconds")
    return n


def analyze(raw, mode):
    """Independent arithmetic using integer offsets from the scheduled release."""
    require(raw["schema"] == "qnx.chain-trace/v1" and raw["origin"] == "qnx8-application",
            "expected original QNX application trace")
    require(mode in MODES, "unexpected sample mode")
    clock = re.fullmatch(r"monotonic-(\d+)", raw["clock_domain"])
    require(clock and raw["run_id"] == mode + "-" + clock[1], "run/clock mismatch")
    require(raw["correlation_id"] == "event-1", "unexpected correlation")
    release = number(raw["expected_ns"])
    deadline = number(raw["global_budget_ns"])
    pub_limit = number(raw["publication_budget_ns"])
    require((deadline, pub_limit) == (100 * MS, 20 * MS), "unexpected chain budgets")
    steps = raw["stages"]
    require([s["node_id"] for s in steps] == IDS, "incorrect stage identity or order")
    require([number(s["budget_ns"]) for s in steps] == [20 * MS, 30 * MS, 30 * MS],
            "unexpected local budgets")
    for s in steps:
        require(s.get("clock_domain") == raw["clock_domain"] and
                s.get("correlation_id") == raw["correlation_id"], "incomparable stages")
    starts = [number(s["received_ns"]) for s in steps]
    ends = [number(s["finished_ns"]) for s in steps]
    durations = [b - a for a, b in zip(starts, ends)]
    gaps = [a - b for a, b in zip(starts, [release] + ends[:-1])]
    require(min(durations + gaps) >= 0, "non-monotonic event")
    elapsed = sum(durations) + sum(gaps)
    require(elapsed == ends[-1] - release, "timing decomposition")
    publication = gaps[0] + durations[0]
    late = [t > s["budget_ns"] for t, s in zip(durations, steps)]
    first = next((i for i in range(3) if late[i] or (i == 0 and publication > pub_limit)), None)
    stages = []
    for i, stage in enumerate(steps):
        downstream = first is not None and i > first
        stages.append(dict(
            node_id=IDS[i], received_ns=starts[i], finished_ns=ends[i],
            local_ns=durations[i], budget_ns=stage["budget_ns"],
            local_status="late" if late[i] else "on_time",
            publication_ns=publication if i == 0 else None,
            publication_late=i == 0 and publication > pub_limit,
            transfer_or_release_ns=gaps[i], downstream_of_observed_delay=downstream,
            downstream_global_miss=downstream and elapsed > deadline))
    return dict(schema="qnx.chain-report/v1", origin=raw["origin"], run_id=raw["run_id"],
                correlation_id=raw["correlation_id"], status="miss" if elapsed > deadline else "pass",
                global_ns=elapsed, global_budget_ns=deadline,
                global_overrun_ns=max(elapsed - deadline, 0),
                first_observed_delay=None if first is None else IDS[first],
                stages=stages, causality_proven=False)


def statistics(samples):
    result = {}
    for mode in MODES:
        group = [s for s in samples if s["mode"] == mode]
        values = [s["report"]["global_ns"] for s in group]
        middle = median(values)
        nearest = min(group, key=lambda s: (abs(s["report"]["global_ns"] - middle), s["file"]))
        result[mode] = dict(count=len(values), min_ns=min(values), max_ns=max(values),
                            mean_ns=sum(values) / len(values), median_ns=middle,
                            representative=nearest["file"])
    result["mean_delta_ns"] = result["late"]["mean_ns"] - result["baseline"]["mean_ns"]
    return result


def compare(actual, expected, location="report"):
    """Fail on missing fields, wrong values, booleans as integers or swapped stages."""
    require(type(actual) is type(expected), f"{location}: type")
    if isinstance(expected, dict):
        for key, value in expected.items():
            require(key in actual, f"{location}: missing {key}")
            compare(actual[key], value, f"{location}.{key}")
    elif isinstance(expected, list):
        require(len(actual) == len(expected), f"{location}: length")
        for i, (a, e) in enumerate(zip(actual, expected)):
            compare(a, e, f"{location}[{i}]")
    else:
        require(actual == expected, f"{location}: expected {expected}, observed {actual}")


def campaign(root, binary_sha, pairs=10):
    require(1 <= pairs <= 20, "pair count")
    require(re.fullmatch(r"[a-f0-9]{64}", binary_sha), "expected independent binary digest")
    checksums = verify_sums(root)
    require(sha(checked_file(root, "chain-probe")) == binary_sha, "compiled binary mismatch")
    capture = read(checked_file(root, "native-chain/capture.json"))
    compare(capture, dict(schema="aegis.native-chain-capture/v1", requested_pairs=pairs,
                          status="collected_not_analyzed", expected_binary_sha256=binary_sha))
    names = [f"{i:02d}-{mode}" for i in range(1, pairs + 1) for mode in MODES]
    checks = capture["checks"]
    require([c["name"] for c in checks] ==
            ["guest-before", "binary-before", *names, "binary-after", "guest-after"],
            "missing or reordered capture checks")
    for check in checks:
        name = check["name"]
        compare(check, {"exit_code": 0}, name)
        for stream in ("stdout", "stderr"):
            file = checked_file(root, f"native-chain/{name}.{stream}")
            require(sha(file) == check[stream + "_sha256"], f"{name}: {stream} mismatch")
        if name.startswith("binary-"):
            require(check["stdout_sha256"] == binary_sha, f"{name}: binary mismatch")
    require(len(capture["samples"]) == len(names), "sample count")
    samples, runs, clocks = [], set(), set()
    for name, sample in zip(names, capture["samples"]):
        mode = name.split("-")[1]
        path = checked_file(root, "native-chain/" + name + ".json")
        raw, digest = read(path), sha(path)
        require(digest == sha(checked_file(root, "native-chain/" + name + ".stdout")),
                f"{name}: stdout mismatch")
        compare(sample, dict(file=name + ".json", mode=mode, sha256=digest, run_id=raw["run_id"]), name)
        require(raw["run_id"] not in runs and raw["clock_domain"] not in clocks,
                f"{name}: repeated session or monotonic origin")
        runs.add(raw["run_id"])
        clocks.add(raw["clock_domain"])
        report = analyze(raw, mode)
        delayed = mode == "late"
        pattern = (report["status"] == ("miss" if delayed else "pass")
                   and report["first_observed_delay"] == (IDS[0] if delayed else None)
                   and report["stages"][0]["publication_late"] == delayed
                   and all(s["local_status"] == "on_time" for s in report["stages"][1:]))
        samples.append(dict(file=sample["file"], sha256=digest, mode=mode,
                            clock_domain=raw["clock_domain"], report=report,
                            expected_pattern_observed=pattern))
    return dict(schema="aegis.b3-recalculation/v1", binary_sha256=binary_sha,
                checked_files=checksums, samples=samples, statistics=statistics(samples),
                scope="Recalculation only. Compare reports, controls, continuity and UI separately.")


def continuity(root):
    workers, ports = [], []
    expected = set(range(20001, 20095))
    for phase in ("before", "after"):
        processes = checked_file(root, f"processes-{phase}.txt").read_text()
        sockets = checked_file(root, f"sockets-{phase}.txt").read_text()
        workers.append(set(re.findall(r"^\s*(\d+)\s+(?:\S*/)?worker\s*$", processes, re.M)))
        ports.append({int(m[1]) for line in sockets.splitlines()
                      if re.match(r"\s*tcp\S*\s", line) and re.search(r"\bLISTEN\b", line)
                      and (m := re.search(r"\s127\.0\.0\.1[.:](\d+)\s", line))
                      and int(m[1]) in expected})
    require(workers[0] == workers[1] and len(workers[0]) == 25, "worker PID continuity")
    require(ports[0] == ports[1] == expected, "industrial listeners")
    result = dict(workers_before=len(workers[0]), workers_after=len(workers[1]),
                  same_worker_pids=True, ports_before=len(ports[0]), ports_after=len(ports[1]),
                  all_expected_ports_preserved=True)
    compare(read(checked_file(root, "industrial-continuity.json")), result)
    return result


def negative_controls(root, samples):
    controls = []
    for name in ("missing-correlation", "different-clock"):
        path = checked_file(root, f"negative-controls/{name}.json")
        raw = read(path)
        report = read(checked_file(root, f"negative-controls/{name}.report.json"))
        derived = raw.get("origin") == "synthetic"
        if derived:
            # Offline copies have their own identity. Resolve the parent by bytes.
            compare(raw, {"run_id": "offline-" + name}, name)
            compare(report, {"evidence_type": "modified-offline-control",
                             "source_trace_sha256": sha(path)}, name)
            matches = [s for s in samples if s["sha256"] == report.get("original_native_sha256")]
        else:
            matches = [s for s in samples if s["report"]["run_id"] == raw.get("run_id")]
        require(len(matches) == 1, f"{name}: no unique original")
        parent = matches[0]
        original = read(checked_file(root, "native-chain/" + parent["file"]))
        if "original_native_sha256" in report:
            require(report["original_native_sha256"] == parent["sha256"], f"{name}: parent hash")
        # Only the two provenance labels and the single test field may differ.
        if derived:
            original = {**original, "origin": "synthetic", "run_id": "offline-" + name}
        require(raw["origin"] == original["origin"] and
                [s["node_id"] for s in raw["stages"]] == IDS, f"{name}: identity")
        field = "correlation_id" if name == "missing-correlation" else "clock_domain"
        altered = []
        for i, (actual, source) in enumerate(zip([raw, *raw["stages"]],
                                                [original, *original["stages"]])):
            if actual.get(field) != source[field]:
                if field == "correlation_id":
                    require(field not in actual, "expected absent correlation")
                else:
                    require(isinstance(actual.get(field), str) and actual[field], "expected clock")
                altered.append(i)
                actual[field] = source[field]
        require(len(altered) == 1 and raw == original, f"{name}: unexpected modifications")
        expected = dict(schema="qnx.chain-report/v1", status="indeterminate",
                        first_observed_delay=None, global_ns=None, stages=[], causality_proven=False)
        compare(report, expected, name)
        if "source_trace_sha256" in report:
            require(report["source_trace_sha256"] == sha(path), f"{name}: digest")
        controls.append(dict(file=path.name, sha256=sha(path), parent=parent["file"],
                             field=field, changed_index=altered[0], report=expected,
                             origin=raw["origin"], run_id=raw["run_id"],
                             original_native_sha256=parent["sha256"]))
    return controls


def review(root, result):
    for sample in result["samples"]:
        name = Path(sample["file"]).stem
        path = checked_file(root, f"analysis/{name}.report.json")
        actual = read(path)
        compare(actual, sample["report"], name)
        if "source_trace_sha256" in actual:
            require(actual["source_trace_sha256"] == sample["sha256"], f"{name}: report digest")
        sample["analysis_sha256"] = sha(path)
    result["controls"] = negative_controls(root, result["samples"])
    result["continuity"] = continuity(root)
    result["scope"] = ("Archived capture, binary bytes, reports, controls and endpoint snapshots. "
                       "Review source revision, aggregate summary, build and UI separately.")
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("campaign", type=Path)
    parser.add_argument("--binary-sha256", required=True)
    parser.add_argument("--pairs", type=int, default=10)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    root = args.campaign.resolve(strict=True)
    output = args.output.resolve()
    require(not output.is_relative_to(root) and
            not output.is_relative_to(Path(__file__).resolve().parents[1]),
            "choose a new private file outside the campaign and checkout")
    with output.open("x", encoding="utf-8") as f:
        try:
            result = review(root, campaign(root, args.binary_sha256, args.pairs))
        except (ValueError, KeyError, TypeError, OSError) as exc:
            json.dump({"status": "incomplete", "error": str(exc)}, f)
            raise
        json.dump(result, f, indent=2)
    if not all(s["expected_pattern_observed"] for s in result["samples"]):
        sys.exit("Unexpected measured pattern. Inspect the retained recalculation.")


if __name__ == "__main__":
    main()
