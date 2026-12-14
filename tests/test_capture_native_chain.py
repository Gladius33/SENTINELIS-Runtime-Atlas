import argparse
import importlib.util
import json
from pathlib import Path
import sys
import tempfile
import unittest

SCRIPTS = Path(__file__).resolve().parents[1] / "scripts"
sys.path.insert(0, str(SCRIPTS))
try:
    SPEC = importlib.util.spec_from_file_location(
        "capture_native_chain", SCRIPTS / "capture_native_chain.py")
    MOD = importlib.util.module_from_spec(SPEC)
    SPEC.loader.exec_module(MOD)
finally:
    sys.path.remove(str(SCRIPTS))


class NativeChainCaptureTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.key = self.root / "key-fixture"
        self.key.write_text("not a real key")
        self.binary = b"mock binary"
        self.args = argparse.Namespace(execute_lab=True, pairs=1, timeout=30,
            target="lab@127.0.0.1", port=2222, identity=str(self.key),
            remote_probe="/lab/chain-probe",
            expected_sha256=MOD.digest(self.binary), output=self.root / "capture")
        self.calls = []

    def send(self, cmd, script, timeout, limit):
        self.calls.append(script)
        self.assertIn("StrictHostKeyChecking=yes", cmd)
        if b"cat /lab/chain-probe" in script:
            return 0, self.binary, b""
        if b"exec /lab/chain-probe" in script:
            mode = "late" if script.endswith(b"late\n") else "baseline"
            payload = {"schema": "qnx.chain-trace/v1",
                       "origin": "qnx8-application", "run_id": mode + "-123",
                       "stages": [{}, {}, {}]}
            return 0, json.dumps(payload).encode(), b""
        return 0, b"mock guest identification", b""

    def test_collection_preserves_original_bytes(self):
        result = MOD.capture(self.args, self.send)
        self.assertEqual(result["status"], "collected_not_analyzed")
        self.assertEqual(len(result["samples"]), 2)
        for sample in result["samples"]:
            path = self.args.output / sample["file"]
            self.assertEqual(MOD.digest(path.read_bytes()), sample["sha256"])
            self.assertEqual(path.read_bytes(), path.with_suffix(".stdout").read_bytes())

    def test_no_authorization_no_calls(self):
        self.args.execute_lab = False
        with self.assertRaises(ValueError):
            MOD.capture(self.args, self.send)
        self.assertEqual(self.calls, [])
        self.assertFalse(self.args.output.exists())

    def test_hash_mismatch_stops_before_execution(self):
        self.args.expected_sha256 = "0" * 64
        with self.assertRaises(ValueError):
            MOD.capture(self.args, self.send)
        self.assertFalse(any(b"exec " in x for x in self.calls))
        self.assertEqual(json.loads((self.args.output / "capture.json").read_text())
                         ["status"], "incomplete")

    def test_remote_failure_retains_raw_output(self):
        def fail(cmd, script, timeout, limit):
            if b"exec /lab/chain-probe" in script:
                return 255, b"partial", b"connection lost"
            return self.send(cmd, script, timeout, limit)
        with self.assertRaises(RuntimeError):
            MOD.capture(self.args, fail)
        self.assertEqual((self.args.output / "01-baseline.stdout").read_bytes(),
                         b"partial")
        self.assertFalse((self.args.output / "01-late.json").exists())

    def test_unsafe_path_rejected(self):
        self.args.remote_probe = "/lab/probe;other"
        with self.assertRaises(ValueError):
            MOD.capture(self.args, self.send)
        self.assertEqual(self.calls, [])


if __name__ == "__main__":
    unittest.main()
