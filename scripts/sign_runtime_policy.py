#!/usr/bin/env python3
"""Offline lab configuration signer. Never copy signing material to QNX."""
import argparse
import json
from pathlib import Path
import struct
import subprocess
import tempfile

FIELDS=("epoch","controller_a_type","controller_b_type","observer_type","guard_type","actuator_type","budget_a","budget_b","shared_budget","max_command","freshness_ms","grant_ms")
MAGIC=0x4145474953363031
def encode(cfg):
    if not isinstance(cfg,dict) or set(cfg)!=set(FIELDS) or any(type(cfg[k]) is not int for k in FIELDS):
        raise ValueError("exact integer configuration required")
    e,*rest=(cfg[k] for k in FIELDS)
    ids=rest[:5];a,b,shared,cmd,fresh,grant=rest[5:]
    if not 0<e<2**64-1 or len(set(ids))!=5 or not all(0<i<2**32 for i in ids):
        raise ValueError("epoch/type IDs")
    if not (0<a<=shared<=10**9 and 0<b<=shared and 0<cmd<=min(a,b) and 0<grant<=fresh<=60000):
        raise ValueError("budget/time limits")
    return struct.pack("<13Q",MAGIC,*(cfg[k] for k in FIELDS))

def main():
    p=argparse.ArgumentParser()
    p.add_argument("config",type=Path);p.add_argument("--signing-key",type=Path,required=True);p.add_argument("--output",type=Path,required=True)
    a=p.parse_args()
    try:
        if a.config.stat().st_size>16384:raise ValueError("configuration too large")
        b=encode(json.loads(a.config.read_text()))
        with tempfile.TemporaryDirectory() as d:
            raw=Path(d)/"policy";raw.write_bytes(b)
            pub=subprocess.check_output(["openssl","pkey","-in",str(a.signing_key),"-pubout","-outform","DER"],timeout=30)
            prefix=bytes.fromhex("302a300506032b6570032100")
            if len(pub)!=44 or not pub.startswith(prefix):raise ValueError("Ed25519 signing key required")
            sig=subprocess.check_output(["openssl","pkeyutl","-sign","-rawin","-inkey",str(a.signing_key),"-in",str(raw)],timeout=30)
            if len(sig)!=64:raise ValueError("unexpected signature length")
            a.output.mkdir(mode=0o700,parents=False,exist_ok=False)
            for name,data in (("policy.bin",b),("trust.pub",pub[len(prefix):]),("policy.sig",sig)):
                with (a.output/name).open("xb") as f:f.write(data)
        print("Signed lab policy generated; provision trust.pub independently, keep signing key offline.")
    except (ValueError,OSError,subprocess.SubprocessError) as e:p.exit(1,f"signing failed: {e}\n")
if __name__=="__main__":main()
