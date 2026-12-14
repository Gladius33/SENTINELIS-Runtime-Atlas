import sys,unittest
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"scripts"))
from factory_lab import enrich_factory
class FactoryLabTest(unittest.TestCase):
    def test_declared_not_observed(self):
        s={"nodes":[{"node_id":"pid:42","kind":"process"}],"relations":[]}
        data="FACTORY_LAB_V1\nplant|-|site|Plant|-|-|-|-|-\na|plant|sector|Area|-|-|-|-|-\nb|a|area|Line|-|-|-|-|-\nm|b|machine|Conveyor|Lab|Ref|SIM-1|-|-\nc|m|sensor|Temp|ifm|TA2405|SIM-2|IO-Link|port 1\nLIVE|m|42|1|21"
        enrich_factory(s,{"exit_code":0,"output":data})
        self.assertEqual(len(s["nodes"]),6)
        self.assertTrue(all(n["facet"]=="declared" for n in s["nodes"][1:]))
        self.assertEqual(s["relations"][-1]["kind"],"lab_runtime_claim")
        self.assertIn("lab_local_attachment",[r["kind"] for r in s["relations"]])
    def test_malformed(self):
        with self.assertRaises(ValueError):enrich_factory({"nodes":[],"relations":[]},{"exit_code":0,"output":"FACTORY_LAB_V1\na|missing|machine|X|Lab|Ref|SIM-1|-|-"})
