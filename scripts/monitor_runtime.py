#!/usr/bin/env python3
"""Bounded read-only SSH status sampling, no automatic recovery or privilege changes."""
import argparse
import json
from pathlib import Path
import re
import subprocess
import tempfile
import time
from discover import ROOT,ssh_command,exchange
from deployment import canonical,write_new,sync_dir

def sample(args):
    if not re.fullmatch(r"/[A-Za-z0-9_./-]{1,240}",args.client) or any(x in (".","..") for x in args.client.split("/")):raise ValueError("absolute approved client path required")
    if not 1<=args.pid<=2147483647 or not 0<=args.chid<=2147483647 or not 1<=args.type_id<=4294967295 or not 1<=args.epoch<2**64-1:raise ValueError("invalid endpoint or epoch")
    if not 1<=args.samples<=60 or not 1<=args.interval<=60 or not 1<=args.timeout<=15:raise ValueError("sampling bounds")
    remote=f"{args.client} {args.pid} {args.chid} {args.type_id} {args.epoch} status 0 0"
    cmd=ssh_command(args.target,args.port,args.identity,remote)
    rows=[]
    for i in range(args.samples):
        row={"sequence":i+1,"host_monotonic_ns":str(time.monotonic_ns()),"health":"unknown"}
        try:
            rc,out,_=exchange(cmd,b"",args.timeout,limit=4096)
            if rc:raise ValueError("status unavailable or denied")
            line=out.decode("ascii").strip()
            with tempfile.TemporaryDirectory() as d:
                p=Path(d)/"request.json";p.write_bytes(canonical({"schema":"aegis.status-import/v1","expected_epoch":str(args.epoch),"line":line}))
                raw=subprocess.check_output([str(args.core),"import-status",str(p)],stderr=subprocess.DEVNULL,timeout=5)
            row["report"]=json.loads(raw);row["health"]=row["report"]["health"];row["raw_line"]=line
        except (ValueError,OSError,TimeoutError,subprocess.SubprocessError):
            row["reason"]="query failed, denied, timed out or invalid; status unknown"
        rows.append(row)
        if i+1<args.samples:time.sleep(args.interval)
    return {"schema":"aegis.monitor/v1","mode":"read_only_target_reported","target":f"{args.target}:{args.port}","epoch":str(args.epoch),"samples":rows,"warning":"Reported snapshots, not physical proof or continuous event coverage. SSH host identity checked by OpenSSH; target process provenance remains limited to native client checks."}
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("target");p.add_argument("--port",type=int,default=22);p.add_argument("--identity");p.add_argument("--client",required=True)
    for k in ("pid","chid","type-id","epoch"):p.add_argument("--"+k,type=int,required=True)
    p.add_argument("--samples",type=int,default=1);p.add_argument("--interval",type=int,default=2);p.add_argument("--timeout",type=int,default=5)
    p.add_argument("--core",type=Path,default=ROOT/"target/debug/aegis-core");p.add_argument("--output",type=Path,required=True)
    a=p.parse_args()
    try:
        report=sample(a);write_new(a.output,canonical(report));sync_dir(a.output.parent);print("Read-only status report written; unavailable samples remain unknown.")
    except (ValueError,OSError,subprocess.SubprocessError) as e:p.exit(1,f"monitor refused: {e}\n")
if __name__=="__main__":main()
