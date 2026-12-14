#!/usr/bin/env python3
"""Independent synthetic transcript fixture, not QNX evidence."""
import sys
import unittest
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"scripts"))
from native_oracle import analyze
def fixture():
    rows=["AEGIS_NATIVE_CAMPAIGN_V1 epoch=7"]
    def case(name,line,rc=0,timing=True):
        rows.append("CASE "+name)
        if timing:rows.append("AEGIS_IPC_NS 1000")
        rows.extend([line,f"END {name} {rc}"])
    def status(name,total,seq,context):
        case(name,f"AEGIS_STATUS_V1 epoch=7 locked=0 obs_seq={seq} context={context} reserved=0 confirmed={total} sample_ms=123 code=0")
    def reply(name,code,total,token=0,subject=0,amount=0):
        case(name,f"REPLY code={code} epoch=7 token={token} subject={subject} amount={amount} total={total}",0 if code==0 else 6)
    status("guard_initial",0,0,0);status("actuator_initial",0,0,0)
    for name in ("probe_a","probe_b","probe_obs"):case(name,"CONNECT_DENIED errno=13",3,False)
    reply("missing",4,0);reply("observe",0,0)
    for i in range(1,13):
        if i<=10:reply(f"cmd_{i}",0,i*10,i,(i-1)%2,10)
        else:reply(f"cmd_{i}",6,100)
    reply("replay",3,100)
    status("guard_final",100,1,1);status("actuator_final",100,0,0)
    rows.append("AEGIS_NATIVE_CAMPAIGN_DONE")
    return ("\n".join(rows)+"\n").encode()
class Tests(unittest.TestCase):
    def test_exact_transcript(self):
        r=analyze(fixture(),7);self.assertEqual(r["verdict"],"transcript_consistent");self.assertEqual(r["timing"]["samples"],10);self.assertEqual(r["actuator_reported"],100)
    def test_missing_and_forged_records(self):
        for bad in (fixture().replace(b"AEGIS_NATIVE_CAMPAIGN_DONE",b""),fixture().replace(b"CONNECT_DENIED errno=13",b"CONNECT_DENIED errno=2",1),fixture().replace(b"END probe_a 3",b"END probe_a 0"),fixture().replace(b"amount=10 total=100",b"amount=10 total=110"),fixture().replace(b"confirmed=100",b"confirmed=90",1),fixture().replace(b"CASE cmd_3",b"CASE cmd_4"),fixture().replace(b"AEGIS_IPC_NS 1000\nREPLY code=0 epoch=7 token=1",b"REPLY code=0 epoch=7 token=1"),fixture()+b"extra\n"):
            with self.subTest(bad=bad[:40]),self.assertRaises(ValueError):analyze(bad,7)
    def test_wrong_epoch(self):
        with self.assertRaises(ValueError):analyze(fixture(),8)
if __name__=="__main__":unittest.main()
