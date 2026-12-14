import os
from pathlib import Path
import subprocess
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch
ROOT=Path(__file__).resolve().parents[1]
sys.path.insert(0,str(ROOT/"scripts"))
from discover import collect,coverage,PROFILES
FAKE=ROOT/"tests/fixtures/fake-qnx-bin"
class ShellCollector(unittest.TestCase):
 def test_all_profiles_through_fake_ssh(self):
  with patch.dict(os.environ,{"PATH":str(FAKE)+":"+os.environ["PATH"]}):
   for profile in PROFILES:
    with self.subTest(profile=profile):
     snap=collect(SimpleNamespace(target="fixture@localhost",port=2222,identity="",timeout=30,profile=profile))
     c=coverage(snap)
     self.assertEqual(c["process_rows"],3)
     self.assertEqual(c["completeness"],"unknown")
     self.assertIn("SYNTHETIC-LAB",next(s["output"] for s in snap["sections"] if s["id"]=="system"))
     self.assertEqual(c["probes"],5 if profile=="quick" else 11 if profile=="standard" else 18)
     self.assertEqual(c["unavailable"],[] if profile=="quick" else ["abilities"])
if __name__=="__main__":unittest.main()
