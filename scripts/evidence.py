#!/usr/bin/env python3
"""Local evidence journal, content-addressed artifacts, independently signed checkpoints."""
import argparse
import fcntl
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
from contextlib import contextmanager
from deployment import canonical,digest,strict_json,read,write_new,sync_dir,sign,verify_signature,label

KINDS={"inventory","topology","workflow","policy_review","verification","fault_campaign","dosing","threat_review","deployment_review","stage_receipt","runtime_status","operator_review","native_lab"}
SOURCES={"host_simulation","operator_declared","target_reported","host_observed"}
MAX_RECORDS=512
LIMIT=8*1024*1024
ZERO="0"*64
def hexhash(v):return isinstance(v,str) and re.fullmatch("[0-9a-f]{64}",v) is not None
def check_dir(d):
    if d.is_symlink() or not d.is_dir() or d.stat().st_uid!=os.geteuid() or d.stat().st_mode&0o022:raise ValueError("trusted owner-only journal directory required")
@contextmanager
def locked(d):
    check_dir(d)
    fd=os.open(d/".lock",os.O_RDWR|os.O_CREAT|os.O_NOFOLLOW|os.O_NONBLOCK,0o600)
    try:
        fcntl.flock(fd,fcntl.LOCK_EX)
        yield
    finally:os.close(fd)
def init(d,journal_id,manifest_sha256):
    if not hexhash(manifest_sha256):raise ValueError("manifest digest required")
    d.mkdir(mode=0o700)
    (d/"objects").mkdir(mode=0o700)
    write_new(d/"journal.json",canonical({"schema":"aegis.evidence/v1","journal_id":label(journal_id),"manifest_sha256":manifest_sha256,"records":[]}))
    sync_dir(d/"objects");sync_dir(d);sync_dir(d.parent)
def load(d):
    raw=read(d/"journal.json",LIMIT);j=strict_json(raw)
    if not isinstance(j,dict) or set(j)!={"schema","journal_id","manifest_sha256","records"} or j["schema"]!="aegis.evidence/v1" or not hexhash(j["manifest_sha256"]) or not isinstance(j["records"],list) or len(j["records"])>MAX_RECORDS:raise ValueError("invalid journal")
    label(j["journal_id"]);check_dir(d/"objects")
    prev=ZERO;used={};total=0
    for i,r in enumerate(j["records"],1):
        if not isinstance(r,dict) or set(r)!={"sequence","kind","source","artifact_sha256","size","previous","record_sha256"}:raise ValueError("invalid record fields")
        core={k:v for k,v in r.items() if k!="record_sha256"}
        if type(r["sequence"]) is not int or r["sequence"]!=i or r["previous"]!=prev or r["kind"] not in KINDS or r["source"] not in SOURCES or not hexhash(r["artifact_sha256"]) or type(r["size"]) is not int or not 0<=r["size"]<=LIMIT:raise ValueError("invalid record")
        expected=digest(canonical({"journal_id":j["journal_id"],"manifest_sha256":j["manifest_sha256"],"record":core}))
        if expected!=r["record_sha256"]:raise ValueError("record chain mismatch")
        if r["artifact_sha256"] not in used:
            b=read(d/"objects"/r["artifact_sha256"],LIMIT)
            if digest(b)!=r["artifact_sha256"] or len(b)!=r["size"]:raise ValueError("artifact mismatch")
            used[r["artifact_sha256"]]=len(b);total+=len(b)
            if total>128*1024*1024:raise ValueError("journal object budget")
        elif used[r["artifact_sha256"]]!=r["size"]:raise ValueError("inconsistent object size")
        prev=expected
    if raw!=canonical(j):raise ValueError("noncanonical journal")
    return j,prev
def append(d,kind,source,artifact):
    if kind not in KINDS or source not in SOURCES:raise ValueError("invalid evidence classification")
    b=read(artifact,LIMIT);h=digest(b)
    with locked(d):
        j,head=load(d)
        if len(j["records"])>=MAX_RECORDS:raise ValueError("journal capacity")
        sizes={r["artifact_sha256"]:r["size"] for r in j["records"]}
        if sum(sizes.values())+(0 if h in sizes else len(b))>128*1024*1024:raise ValueError("journal object budget")
        path=d/"objects"/h
        try:write_new(path,b)
        except FileExistsError:
            if read(path,LIMIT)!=b:raise ValueError("object mismatch")
        sync_dir(d/"objects")
        r={"sequence":len(j["records"])+1,"kind":kind,"source":source,"artifact_sha256":h,"size":len(b),"previous":head}
        r["record_sha256"]=digest(canonical({"journal_id":j["journal_id"],"manifest_sha256":j["manifest_sha256"],"record":r}))
        j["records"].append(r)
        fd,tmp=tempfile.mkstemp(prefix=".journal-",dir=d)
        try:
            with os.fdopen(fd,"wb") as f:f.write(canonical(j));f.flush();os.fsync(f.fileno())
            os.replace(tmp,d/"journal.json");sync_dir(d)
        finally:
            if os.path.exists(tmp):os.unlink(tmp)
        return r
def checkpoint_data(j,head):
    return {"schema":"aegis.evidence-checkpoint/v1","journal_id":j["journal_id"],"manifest_sha256":j["manifest_sha256"],"count":len(j["records"]),"head_sha256":head}
def seal(d,key,output):
    with locked(d):
        j,head=load(d);raw=canonical(checkpoint_data(j,head))
        output.mkdir(mode=0o700)
        write_new(output/"checkpoint.json",raw);write_new(output/"checkpoint.sig",sign(raw,key))
        sync_dir(output);sync_dir(output.parent)
    return {"checkpoint_sha256":digest(raw),"count":len(j["records"])}
def verify(d,checkpoint,trust):
    with locked(d):
        j,head=load(d);raw=read(checkpoint/"checkpoint.json",65536);sig=read(checkpoint/"checkpoint.sig",64)
        verify_signature(raw,sig,read(trust,32))
        if raw!=canonical(checkpoint_data(j,head)):raise ValueError("signed checkpoint differs from current journal (truncation, substitution or unsealed extension)")
        return {"schema":"aegis.evidence-review/v1","mode":"signed_checkpoint_verified","checkpoint_hex":raw.hex(),"signature_hex":sig.hex(),"checkpoint":strict_json(raw),"records":j["records"],"truth_attested":False}
def main():
    p=argparse.ArgumentParser(description=__doc__);sub=p.add_subparsers(dest="action",required=True)
    for name in ("init","append","seal","verify"):
        q=sub.add_parser(name);q.add_argument("--journal",type=Path,required=True)
        if name=="init":q.add_argument("--id",required=True);q.add_argument("--manifest-sha256",required=True)
        elif name=="append":
            q.add_argument("--kind",choices=sorted(KINDS),required=True);q.add_argument("--source",choices=sorted(SOURCES),required=True);q.add_argument("--artifact",type=Path,required=True)
        elif name=="seal":q.add_argument("--key",type=Path,required=True);q.add_argument("--output",type=Path,required=True)
        else:q.add_argument("--checkpoint",type=Path,required=True);q.add_argument("--trust",type=Path,required=True)
    a=p.parse_args()
    try:
        if a.action=="init":init(a.journal,a.id,a.manifest_sha256);r={"mode":"empty_journal"}
        elif a.action=="append":r=append(a.journal,a.kind,a.source,a.artifact)
        elif a.action=="seal":r=seal(a.journal,a.key,a.output)
        else:r=verify(a.journal,a.checkpoint,a.trust)
        print(json.dumps(r,sort_keys=True))
    except (ValueError,OSError,KeyError,TypeError,subprocess.SubprocessError) as e:p.exit(1,f"evidence refused: {e}\n")
if __name__=="__main__":main()
