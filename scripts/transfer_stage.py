#!/usr/bin/env python3
"""Explicit verified transfer into a new directory on an authorized disposable QNX lab."""
import argparse
import json
from pathlib import Path
import re
import shlex
import subprocess
from deployment import ROOT,verified,digest,canonical,write_new,sync_dir
from discover import ssh_command,exchange

def transfer(args):
    raw,sig,data,m=verified(args.bundle,args.trust,args.core)
    target=f"{args.target}:{args.port}"
    if args.approve_manifest!=digest(raw) or m["target_label"]!=target:
        raise ValueError("manifest digest and exact user@host:port target must be approved")
    directory=args.remote_dir
    if not re.fullmatch(r"/[A-Za-z0-9_./-]{1,240}",directory) or directory.endswith("/") or any(x in (".","..","") for x in directory[1:].split("/")):
        raise ValueError("new absolute remote directory required, without traversal")
    if type(args.timeout) is not int or not 1<=args.timeout<=120:
        raise ValueError("transfer timeout bounds")
    def remote(command,body=b"",limit=4096):
        cmd=ssh_command(args.target,args.port,args.identity,command)
        rc,out,_=exchange(cmd,body,args.timeout,limit=limit)
        if rc!=0:raise ValueError("remote staging operation failed; do not activate incomplete directory")
        return out
    # Fixed POSIX shell commands; directory and filenames are validated and quoted.
    dest=shlex.quote(directory)
    remote(f"umask 077; mkdir -m 700 {dest}")
    data["manifest.json"]=raw;data["manifest.sig"]=sig
    for name,value in data.items():
        path=shlex.quote(directory+"/"+name)
        mode="700" if name in ("aegis-server","aegis-client") else "600"
        remote(f"umask 077; set -C; cat > {path} && chmod {mode} {path}",value)
    files=[]
    for name,value in data.items():
        path=shlex.quote(directory+"/"+name)
        echoed=remote(f"cat {path}",limit=len(value)+4096)
        if echoed!=value:raise ValueError("remote readback differs; do not activate")
        files.append({"name":name,"size":len(value),"sha256":digest(echoed)})
    listing=remote(f"ls -a {dest}").decode("ascii").splitlines()
    if set(listing)-{".",".."}!=set(data) or len(listing)!=len(data)+2:
        raise ValueError("unexpected remote directory entries; do not activate")
    return {"schema":"aegis.remote-stage-receipt/v1","mode":"ssh_readback_verified_not_activation","manifest_sha256":digest(raw),"target_label":target,"remote_dir":directory,"files":sorted(files,key=lambda x:x["name"]),"activation":False,"warning":"SSH readback is not proof of durable persistence, current loaded policy, target trust or physical safety. No policy activation."}
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("target");p.add_argument("--port",type=int,default=22);p.add_argument("--identity")
    p.add_argument("--bundle",type=Path,required=True);p.add_argument("--trust",type=Path,required=True);p.add_argument("--core",type=Path,default=ROOT/"target/debug/aegis-core")
    p.add_argument("--approve-manifest",required=True);p.add_argument("--remote-dir",required=True);p.add_argument("--timeout",type=int,default=30);p.add_argument("--receipt",type=Path,required=True)
    a=p.parse_args()
    try:
        # A local receipt collision is rejected before connecting.
        if a.receipt.exists() or a.receipt.is_symlink():raise ValueError("new receipt path required")
        report=transfer(a);write_new(a.receipt,canonical(report));sync_dir(a.receipt.parent);print(json.dumps(report,sort_keys=True))
    except (ValueError,OSError,KeyError,TypeError,subprocess.SubprocessError) as e:p.exit(1,f"transfer refused or incomplete: {e}\n")
if __name__=="__main__":main()
