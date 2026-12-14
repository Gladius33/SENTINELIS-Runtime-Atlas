import sys
import unittest
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from brand_boundary import APPROVED_BRAND, strip_approved_brand


class BrandBoundaryTest(unittest.TestCase):
    def test_exact_brand(self):
        self.assertEqual(strip_approved_brand("Title: " + APPROVED_BRAND), "Title: ")
        self.assertEqual(strip_approved_brand(APPROVED_BRAND.encode()), b"")

    def test_other_markers_remain_visible(self):
        restricted = "senti" + "nelis"
        for sample in (restricted, APPROVED_BRAND.lower(), APPROVED_BRAND + "_other", "x" + APPROVED_BRAND):
            self.assertIn(restricted, strip_approved_brand(sample).lower())
        for marker in ("ops" + "graph", "ops" + "core", "entitle" + "ment", "protected_" + "payloads", "BEGIN " + "PRIVATE KEY"):
            self.assertIn(marker, strip_approved_brand(APPROVED_BRAND + " " + marker))
