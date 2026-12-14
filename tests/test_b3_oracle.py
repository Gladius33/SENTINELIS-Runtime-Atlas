"""Artificial host-only data, including mock capture metadata. No SSH or guest."""
from copy import deepcopy
import json
import subprocess
import sys
from zipfile import ZipFile
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from scripts import b3_oracle as oracle


def trace(mode):
    clock = "monotonic-" + ("1" if mode == "baseline" else "2")
    publication = 18 if mode == "baseline" else 78
    stages = []
    start = 10
    for node, duration, budget in zip(oracle.IDS, (publication - 1, 21, 22), (20, 30, 30)):
        stages.append(dict(node_id=node, received_ns=start * oracle.MS,
                           finished_ns=(start + duration) * oracle.MS,
                           budget_ns=budget * oracle.MS, clock_domain=clock,
                           correlation_id="event-1"))
        start += duration + 2
    return dict(schema="qnx.chain-trace/v1", origin="qnx8-application",
                run_id=mode + "-" + clock.split("-")[1], clock_domain=clock,
                correlation_id="event-1", expected_ns=9 * oracle.MS,
                publication_budget_ns=20 * oracle.MS, global_budget_ns=100 * oracle.MS,
                stages=stages)


class RecalculationTests(unittest.TestCase):
    def test_release_and_handoffs(self):
        for mode, status, elapsed in [("baseline", "pass", 65), ("late", "miss", 125)]:
            r = oracle.analyze(trace(mode), mode)
            self.assertEqual((r["global_ns"], r["status"]), (elapsed * oracle.MS, status))
            self.assertEqual([s["transfer_or_release_ns"] for s in r["stages"]],
                             [1_000_000, 2_000_000, 2_000_000])
            self.assertEqual(r["stages"][0]["publication_ns"], (elapsed - 47) * oracle.MS)
            self.assertEqual(r["first_observed_delay"], None if mode == "baseline" else oracle.IDS[0])
            self.assertEqual(r["global_overrun_ns"], max(elapsed - 100, 0) * oracle.MS)
            self.assertFalse(r["causality_proven"])

    def test_bad_trace(self):
        for key, value in [("received_ns", 1), ("finished_ns", True), ("clock_domain", "other"),
                           ("correlation_id", None), ("node_id", "other"), ("budget_ns", 1)]:
            raw = trace("baseline")
            raw["stages"][1][key] = value
            with self.assertRaises(ValueError):
                oracle.analyze(raw, "baseline")

    def test_publication_can_be_late_without_local_miss(self):
        raw = trace("baseline")
        raw["expected_ns"] = 0
        first = oracle.analyze(raw, "baseline")["stages"][0]
        self.assertTrue(first["publication_late"])
        self.assertEqual(first["local_status"], "on_time")

    def test_median_tie_uses_filename(self):
        rows = [dict(mode=m, file=f"{i}-{m}", report=dict(global_ns=i))
                for m in oracle.MODES for i in [3, 1, 2, 4]]
        group = oracle.statistics(rows)["late"]
        self.assertEqual(group["median_ns"], 2.5)
        self.assertEqual(group["representative"], "2-late")

    def test_modified_report(self):
        original = oracle.analyze(trace("late"), "late")
        changed = deepcopy(original)
        changed["stages"][2]["downstream_of_observed_delay"] = False
        with self.assertRaisesRegex(ValueError, "downstream"):
            oracle.compare(changed, original)

    def test_capture_and_negative_controls(self):
        with TemporaryDirectory() as tmp:
            # Match the CLI's canonical campaign root for direct oracle calls.
            # TMPDIR may be a symlink to the volume holding the test files.
            root = Path(tmp).resolve(strict=True) / "artificial-campaign"
            root.mkdir()
            folder = root / "native-chain"
            folder.mkdir()
            (root / "analysis").mkdir()
            (root / "negative-controls").mkdir()
            (root / "chain-probe").write_bytes(b"fixture")
            binary = oracle.sha(root / "chain-probe")
            capture = dict(schema="aegis.native-chain-capture/v1", requested_pairs=10,
                           status="collected_not_analyzed", expected_binary_sha256=binary,
                           samples=[], checks=[])
            names = [f"{i:02d}-{mode}" for i in range(1, 11) for mode in ("baseline", "late")]
            for name in ("guest-before", "binary-before", *names, "binary-after", "guest-after"):
                stdout = folder / (name + ".stdout")
                stderr = folder / (name + ".stderr")
                stderr.write_bytes(b"")
                if name in names:
                    mode = name[3:]
                    raw = trace(mode)
                    serial = names.index(name) + 1
                    raw["run_id"] = f"{mode}-{serial}"
                    raw["clock_domain"] = f"monotonic-{serial}"
                    for stage in raw["stages"]:
                        stage["clock_domain"] = raw["clock_domain"]
                    stdout.write_text(json.dumps(raw))
                    file = name + ".json"
                    (folder / file).write_bytes(stdout.read_bytes())
                    capture["samples"].append(dict(mode=mode, file=file, sha256=oracle.sha(stdout),
                                                   run_id=raw["run_id"]))
                    report = oracle.analyze(raw, mode)
                    (root / "analysis" / (name + ".report.json")).write_text(json.dumps(report))
                else:
                    stdout.write_bytes(b"fixture")
                capture["checks"].append(dict(name=name, exit_code=0,
                                              stdout_sha256=oracle.sha(stdout),
                                              stderr_sha256=oracle.sha(stderr)))
            (folder / "capture.json").write_text(json.dumps(capture))
            for name in ("missing-correlation", "different-clock"):
                raw = trace("baseline")
                if name == "missing-correlation":
                    del raw["stages"][1]["correlation_id"]
                else:
                    raw["stages"][2]["clock_domain"] = "other"
                path = root / "negative-controls" / (name + ".json")
                path.write_text(json.dumps(raw))
                report = dict(schema="qnx.chain-report/v1", status="indeterminate",
                              first_observed_delay=None, global_ns=None, stages=[], causality_proven=False)
                path.with_suffix(".report.json").write_text(json.dumps(report))
            for phase in ("before", "after"):
                (root / f"processes-{phase}.txt").write_text(
                    "".join(f"{i} worker\n" for i in range(1, 26)))
                (root / f"sockets-{phase}.txt").write_text(
                    "".join(f"tcp 0 0 127.0.0.1.{i} *.* LISTEN\n" for i in range(20001, 20095)))
            (root / "industrial-continuity.json").write_text(json.dumps(dict(
                workers_before=25, workers_after=25, same_worker_pids=True,
                ports_before=94, ports_after=94, all_expected_ports_preserved=True)))
            covered = sorted([*root.rglob("*.json"), *root.glob("*.txt")])
            self.assertEqual(len(covered), 50)
            (root / "SHA256SUMS").write_text("".join(
                f"{oracle.sha(p)}  {p.relative_to(root)}\n" for p in covered))
            bundle = root / "example.zip"
            with ZipFile(bundle, "x") as archive:
                for p in covered:
                    if p.suffix == ".json":
                        archive.write(p, str(p.relative_to(root)))

            def manifest():
                return {p.relative_to(root): oracle.sha(p) for p in root.rglob("*") if p.is_file()}

            scripts = Path(oracle.__file__).parent
            before = manifest()
            inspection = subprocess.check_output([
                sys.executable, "-B", str(scripts / "b3_archive.py"), str(root), str(bundle),
                "--expected-count", "50", "--archive-sha256", oracle.sha(bundle)])
            checked = json.loads(inspection)
            self.assertEqual(checked["compared_files"], 46)
            self.assertEqual(len(checked["manifest_only"]), 4)
            self.assertEqual(checked["archive_only"], [])

            out = Path(tmp) / "recalculation.json"
            command = [sys.executable, "-B", str(scripts / "b3_oracle.py"), str(root),
                       "--binary-sha256", binary, "--output", str(out)]
            subprocess.run(command, check=True)
            result = json.loads(out.read_bytes())
            self.assertEqual(len(result["checked_files"]), 50)
            self.assertEqual(len(result["samples"]), 20)
            self.assertEqual([s["report"]["status"] for s in result["samples"]],
                             ["pass", "miss"] * 10)
            self.assertTrue(all(s["expected_pattern_observed"] for s in result["samples"]))
            self.assertEqual(result["statistics"]["mean_delta_ns"], 60_000_000)
            self.assertEqual([c["report"]["status"] for c in result["controls"]],
                             ["indeterminate", "indeterminate"])
            self.assertEqual(manifest(), before)
            digest = oracle.sha(out)
            self.assertNotEqual(subprocess.run(command, capture_output=True).returncode, 0)
            self.assertEqual(oracle.sha(out), digest)
            self.assertEqual(manifest(), before)

            for name in ("missing-correlation", "different-clock"):
                path = root / "negative-controls" / (name + ".json")
                raw = oracle.read(path)
                raw.update(origin="synthetic", run_id="offline-" + name)
                path.write_text(json.dumps(raw))
                rp = path.with_suffix(".report.json")
                report = oracle.read(rp)
                report.update(evidence_type="modified-offline-control",
                              source_trace_sha256=oracle.sha(path),
                              original_native_sha256=result["samples"][0]["sha256"])
                rp.write_text(json.dumps(report))
            controls = oracle.negative_controls(root, result["samples"])
            self.assertEqual([c["parent"] for c in controls], ["01-baseline.json"] * 2)
            self.assertTrue(all(c["origin"] == "synthetic" for c in controls))
            for bad in (dict(original_native_sha256="0" * 64),
                        dict(original_native_sha256=result["samples"][1]["sha256"]),
                        dict(source_trace_sha256="0" * 64), dict(evidence_type="native")):
                rp.write_text(json.dumps({**report, **bad}))
                with self.assertRaises(ValueError):
                    oracle.negative_controls(root, result["samples"])
            raw["expected_ns"] += 1
            path.write_text(json.dumps(raw))
            rp.write_text(json.dumps({**report, "source_trace_sha256": oracle.sha(path)}))
            with self.assertRaisesRegex(ValueError, "unexpected modifications"):
                oracle.negative_controls(root, result["samples"])

            # This copy is a generated test fixture. Exercise two independent checks.
            (folder / "01-late.json").write_text("{}")
            with self.assertRaisesRegex(ValueError, "checksum mismatch"):
                oracle.campaign(root, binary)
            (root / "SHA256SUMS").write_text(binary + "  chain-probe\n")
            with self.assertRaisesRegex(ValueError, "stdout mismatch"):
                oracle.campaign(root, binary)
            (root / "sockets-after.txt").write_text("")
            with self.assertRaisesRegex(ValueError, "listeners"):
                oracle.continuity(root)


if __name__ == "__main__":
    unittest.main()
