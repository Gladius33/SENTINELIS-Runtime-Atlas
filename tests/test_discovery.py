import sys
from pathlib import Path
import unittest
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"scripts"))
from discover import normalize
RAW=b"""AEGIS_INVENTORY_V1
AEGIS_BEGIN system
QNX lab 8.0.0
AEGIS_END system 0
AEGIS_BEGIN system_info
fixture
AEGIS_END system_info 0
AEGIS_BEGIN processes
 pid name
 1 procnto
 2 example
 2 example
AEGIS_END processes 0
AEGIS_BEGIN channels
permission denied
AEGIS_END channels 1
AEGIS_DONE
"""
class Discovery(unittest.TestCase):
    def test_inventory(self):
        s=normalize(RAW,"fixture")
        self.assertEqual(len([n for n in s["nodes"] if n["kind"]=="process"]),2)
        self.assertEqual(next(n for n in s["nodes"] if n["node_id"]=="probe:channels")["facet"],"unknown")
    def test_truncated(self):
        with self.assertRaises(ValueError):normalize(RAW[:-15],"fixture")
    def test_duplicate(self):
        with self.assertRaises(ValueError):normalize(RAW.replace(b"AEGIS_BEGIN channels",b"AEGIS_BEGIN system"),"fixture")
    def test_non_qnx(self):
        with self.assertRaises(ValueError):normalize(RAW.replace(b"QNX lab",b"Linux lab"),"fixture")
if __name__=="__main__":unittest.main()
