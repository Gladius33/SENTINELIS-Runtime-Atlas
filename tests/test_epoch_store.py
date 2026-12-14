"""Fault-inject startup storage and check G09 account argument handling on Linux."""
from pathlib import Path
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]


class EpochStorage(unittest.TestCase):
    def test_storage_errors(self):
        with tempfile.TemporaryDirectory() as tmp:
            directory = Path(tmp) / "state"
            directory.mkdir(mode=0o700)
            exe = Path(tmp) / "storage-test"
            subprocess.run(["cc", "-D_POSIX_C_SOURCE=200809L", "-std=c11",
                            "-Wall", "-Wextra", "-Werror", str(ROOT / "tests/epoch_store.c"),
                            "-o", str(exe)], check=True)
            result = subprocess.run([exe, directory], capture_output=True, text=True, check=True)
            for op in ("write", "short_write", "fsync_file", "close_file", "readback",
                       "contents", "fsync_reopened", "close_reopened", "fsync_directory",
                       "close_directory"):
                self.assertIn(f"op=epoch.{op} errno=5 ", result.stderr)
            self.assertEqual(len(list(directory.glob("guard-*.used"))), 11)
            self.assertEqual(result.stderr.count("op=scan.epoch_not_new "), 11)

    def test_campaign_account_syntax(self):
        # No client is run. Unsupported accounts must fail before platform checks.
        for accounts in ("1001", "1:1,2:2,3:3", "1:1,2:2,1:3,4:4", "1:1,2:2,3:3,4:0",
                         "1:1,2:2,03:3,4:4", "1:1,2:2,3:3,2147483648:4"):
            result = subprocess.run(["sh", ROOT / "qnx/runtime/campaign.sh", "--run-lab",
                                     "/unused", accounts, "1", "1", "1", "1", "1",
                                     "1", "2", "3", "4:5"], text=True, capture_output=True)
            self.assertEqual(result.returncode, 2)
            self.assertNotIn("QNX guest required", result.stderr)


if __name__ == "__main__":
    unittest.main()
