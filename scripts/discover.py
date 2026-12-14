#!/usr/bin/env python3
"""Bounded lab SSH transport and initial normalization."""
import argparse
import json
import os
from pathlib import Path
import re
import selectors
import subprocess
import time
import tempfile

from factory_lab import enrich_factory

ROOT=Path(__file__).resolve().parents[1]
LIMIT=4*1024*1024
PROFILES=("quick","standard","deep","industrial","medical","comprehensive")
SECTIONS=set("capabilities version system system_info processes threads scheduling channels abilities family network timers interrupts limits affinity files libraries memory_summary factory_lab factory_sockets".split())

def normalize(raw,target,profile=None):
    if len(raw)>LIMIT:raise ValueError("collection output limit")
    lines=raw.decode("utf-8").splitlines()
    if not lines or lines[0]!="AEGIS_INVENTORY_V1" or lines[-1]!="AEGIS_DONE":
        raise ValueError("incomplete collector output")
    sections,seen=[],set()
    i=1
    while i<len(lines)-1:
        match=re.fullmatch(r"AEGIS_BEGIN ([a-z_]+)",lines[i])
        if not match or match[1] not in SECTIONS or match[1] in seen:
            raise ValueError("unexpected section")
        key=match[1];seen.add(key);i+=1;buf=[]
        while i<len(lines)-1 and not lines[i].startswith("AEGIS_END "):
            if lines[i].startswith("AEGIS_"):raise ValueError("ambiguous framing")
            buf.append(lines[i]);i+=1
        if i>=len(lines)-1:raise ValueError("missing section end")
        end=re.fullmatch(r"AEGIS_END "+key+r" ([0-9]{1,3})",lines[i])
        output="\n".join(buf).rstrip()
        if not end or int(end[1])>255 or len(output.encode())>262144:raise ValueError("invalid section")
        sections.append(dict(id=key,exit_code=int(end[1]),output=output));i+=1
    if not {"system","system_info","processes"}<=seen:raise ValueError("missing baseline")
    if profile is not None:
        expected={"system","version","capabilities","system_info","processes"}
        if profile!="quick":expected.update("threads scheduling channels abilities family network".split())
        if profile in ("deep","industrial","medical","comprehensive"):expected.update("timers interrupts limits affinity files libraries memory_summary".split())
        if "factory_lab" in seen and profile in ("industrial","comprehensive"):expected.update(("factory_lab","factory_sockets"))
        if seen!=expected:raise ValueError("incomplete or unexpected profile sections")
        version=next(s for s in sections if s["id"]=="version")
        if version["exit_code"]!=0 or not re.match(r"^8(?:\.|$)",version["output"]):raise ValueError("QNX 8 required")
    system=next(s for s in sections if s["id"]=="system")
    if system["exit_code"]!=0 or not system["output"].startswith("QNX "):raise ValueError("not QNX")
    nodes=[dict(node_id="target",kind="target",label=target,facet="observed")]
    relations=[]
    for s in sections:
        sid="probe:"+s["id"]
        nodes.append(dict(node_id=sid,kind="section",label=s["id"],facet="observed" if s["exit_code"]==0 else "unknown"))
        relations.append(dict(source_id="target",target_id=sid,kind="collected",facet="observed"))
        if s["id"]!="processes" or s["exit_code"]!=0:continue
        pids=set()
        for line in s["output"].splitlines():
            m=re.fullmatch(r"\s*(\d{1,10})\s+(.+?)\s*",line)
            if not m or m[1] in pids or len(m[2].encode())>512:continue
            pids.add(m[1]);pid="pid:"+m[1]
            nodes.append(dict(node_id=pid,kind="process",label=m[2],facet="observed"))
            relations.append(dict(source_id="target",target_id=pid,kind="observed_process",facet="observed"))
            if len(nodes)>10000:raise ValueError("node capacity exceeded")
    snapshot=dict(schema="aegis.inventory/v1",target=target,nodes=nodes,relations=relations,sections=sections)
    for section in sections:
        if section["id"]=="factory_lab":enrich_factory(snapshot,section)
    return snapshot

def ssh_command(target,port,identity,remote):
    if not isinstance(target,str) or not re.fullmatch(r"[A-Za-z0-9_][A-Za-z0-9_.-]*@[A-Za-z0-9][A-Za-z0-9_.-]*",target) or len(target)>256:
        raise ValueError("use explicit user@hostname or user@IPv4")
    if type(port) is not int or not 1<=port<=65535:raise ValueError("invalid port")
    if not isinstance(identity,(str,type(None))) or (identity and (len(identity)>4096 or "\x00" in identity)):raise ValueError("invalid identity")
    cmd=["ssh","-F","/dev/null","-T","-o","BatchMode=yes","-o","StrictHostKeyChecking=yes","-o","IdentitiesOnly=yes","-o","ForwardAgent=no","-o","ClearAllForwardings=yes","-o","ConnectTimeout=10","-p",str(port)]
    if identity:
        key=Path(identity).expanduser()
        if not key.is_file():raise ValueError("identity file not found")
        cmd+=["-i",str(key.resolve())]
    return cmd+["--",target,remote]

def exchange(cmd,script,timeout,limit=LIMIT):
    if type(timeout) is not int or not 1<=timeout<=120:raise ValueError("invalid timeout")
    with tempfile.TemporaryFile() as inp:
        inp.write(script);inp.seek(0)
        with subprocess.Popen(cmd,stdin=inp,stdout=subprocess.PIPE,stderr=subprocess.PIPE) as proc:
            try:
                data={"stdout":bytearray(),"stderr":bytearray()};deadline=time.monotonic()+timeout
                with selectors.DefaultSelector() as sel:
                    sel.register(proc.stdout,selectors.EVENT_READ,"stdout")
                    sel.register(proc.stderr,selectors.EVENT_READ,"stderr")
                    while sel.get_map():
                        remaining=deadline-time.monotonic()
                        if remaining<=0:raise TimeoutError("SSH deadline; remote completion unknown")
                        ready=sel.select(remaining)
                        if not ready:raise TimeoutError("SSH deadline; remote completion unknown")
                        for key,_ in ready:
                            chunk=os.read(key.fileobj.fileno(),65536)
                            if not chunk:sel.unregister(key.fileobj);continue
                            data[key.data].extend(chunk)
                            if sum(map(len,data.values()))>limit:raise ValueError("SSH output limit; remote completion unknown")
                rc=proc.wait(timeout=max(0.1,deadline-time.monotonic()))
                return rc,bytes(data["stdout"]),bytes(data["stderr"])
            finally:
                if proc.poll() is None:proc.kill();proc.wait()

def coverage(snapshot):
    sections=snapshot["sections"]
    unavailable=[s["id"] for s in sections if s["exit_code"]!=0]
    process=next(s for s in sections if s["id"]=="processes")
    rows=[n for n in snapshot["nodes"] if n["kind"]=="process"]
    warnings=["Non-atomic snapshot; permissions and process churn may hide data."]
    if not rows or process["exit_code"]!=0:warnings.append("No reliable process rows decoded.")
    cap=next((s for s in sections if s["id"]=="capabilities"),None)
    if not cap or "timeout=available" not in cap["output"].splitlines():warnings.append("Target timeout unavailable or unknown; host timeout cannot prove remote termination.")
    if unavailable:warnings.append("One or more probes unavailable or failed.")
    return {"probes":len(sections),"successful":len(sections)-len(unavailable),"unavailable":unavailable,"process_rows":len(rows),"warnings":warnings,"completeness":"unknown"}

def collect(args):
    if args.profile not in PROFILES:raise ValueError("invalid profile")
    cmd=ssh_command(args.target,args.port,args.identity,"sh -s -- "+args.profile)
    rc,out,err=exchange(cmd,(ROOT/"collectors/qnx-inventory.sh").read_bytes(),args.timeout)
    if rc!=0:raise RuntimeError(f"SSH or collector failed (exit {rc}); check host key, credentials and QNX version")
    return normalize(out,f'{args.target}:{args.port}',args.profile)

def main():
    p=argparse.ArgumentParser()
    p.add_argument("target");p.add_argument("--port",type=int,default=22);p.add_argument("--identity")
    p.add_argument("--profile",choices=PROFILES,default="quick")
    p.add_argument("--timeout",type=int,default=30);p.add_argument("--output",type=Path,required=True)
    args=p.parse_args()
    if not 1<=args.port<=65535 or not 1<=args.timeout<=120:p.error("invalid port or timeout")
    try:
        snapshot=collect(args)
        fd=os.open(args.output,os.O_WRONLY|os.O_CREAT|os.O_EXCL,0o600)
        with os.fdopen(fd,"w",encoding="utf-8") as f:json.dump(snapshot,f,ensure_ascii=False,indent=2)
        print("inventory written; inspect before sharing")
    except (OSError,ValueError,RuntimeError,TimeoutError,subprocess.TimeoutExpired) as e:p.exit(1,f"collection failed: {e}\n")
if __name__=="__main__":main()
