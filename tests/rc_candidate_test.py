#!/usr/bin/env python3
"""Private source package roundtrip and fail-closed checks."""
import sys,unittest
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"scripts"))
import package_candidate as p
class Tests(unittest.TestCase):
    def test_candidate_exact_reproducibility(self):
        a,m=p.build();b,n=p.build();self.assertEqual(a,b);self.assertEqual(m,n)
        p.verify(a,m);self.assertEqual(m["publication"],"not_authorized")
        self.assertTrue(any(x["path"]=="Cargo.lock" for x in m["files"]))
        self.assertTrue(any(x["path"]=="docs/codelab/README.md" for x in m["files"]))
        with self.assertRaises(ValueError):p.verify(a+b"x",m)
    def test_manifest_corruption(self):
        a,m=p.build();m["files"][0]["sha256"]="0"*64
        with self.assertRaises(ValueError):p.verify(a,m)
if __name__=="__main__":unittest.main()
