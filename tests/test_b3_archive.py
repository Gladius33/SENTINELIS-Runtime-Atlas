"""Synthetic only. No campaign or guest required."""
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from zipfile import ZipFile

from scripts.b3_archive import inspect, sha


class ArchiveReview(unittest.TestCase):
    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.bundle = self.root / "example.zip"
        for name in ("a.json", "b.json", "c.json"):
            (self.root / name).write_bytes(b"{}\n")
        (self.root / "SHA256SUMS").write_text("".join(
            f"{sha(self.root / name)}  {name}\n" for name in ("a.json", "b.json")))

    def test_included_files_and_coverage(self):
        with ZipFile(self.bundle, "w") as archive:
            for name in ("b.json", "c.json"):
                archive.write(self.root / name, "bundle/" + name)
        report = inspect(self.root, self.bundle, 2, sha(self.bundle), "bundle")
        self.assertEqual(report["manifest_only"], ["a.json"])
        self.assertEqual(report["archive_only"], ["c.json"])
        self.assertEqual(report["compared_files"], 2)
        self.assertEqual(report["compared_bytes"], 6)
        self.assertFalse((self.root / "bundle").exists())

    def test_reject_different_bytes_and_missing_coverage(self):
        with ZipFile(self.bundle, "w") as archive:
            archive.writestr("a.json", b"[]\n")
        for count, digest, message in ((2, sha(self.bundle), "content mismatch"),
                                       (3, sha(self.bundle), "manifest count"),
                                       (2, "0" * 64, "digest differs")):
            with self.subTest(message=message), self.assertRaisesRegex(ValueError, message):
                inspect(self.root, self.bundle, count, digest)

    def test_reject_empty_or_ambiguous_bundle(self):
        for name in ("", "child/../a.json"):
            with ZipFile(self.bundle, "w") as archive:
                if name:
                    archive.writestr(name, b"{}\n")
            with self.assertRaises(ValueError):
                inspect(self.root, self.bundle, 2, sha(self.bundle))
