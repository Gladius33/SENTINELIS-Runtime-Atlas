#!/usr/bin/env python3
"""Offline lab deployment preparation. Never connects, activates, or replaces policy."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import stat
import struct
import subprocess
import tempfile
from sign_runtime_policy import encode,FIELDS

ROOT=Path(__file__).resolve().parents[1]
DER_PREFIX=bytes.fromhex("302a300506032b6570032100")
LIMIT=64*1024*1024
ARTIFACTS={"runtime.json":16384,"intent.aegis":1048576,"fragment.secpol":1048576,"policy.bin":104,"policy.sig":64,"system-policy.bin":LIMIT,"aegis-server":LIMIT,"aegis-client":LIMIT}
ROLES={"controller_a","controller_b","observer","guard","actuator"}
ALLOW={("controller_a","guard"),("controller_b","guard"),("observer","guard"),("guard","actuator")}
FORBID={("controller_a","actuator"),("controller_b","actuator"),("observer","actuator")}

def digest(data):return hashlib.sha256(data).hexdigest()
def canonical(value):return (json.dumps(value,sort_keys=True,separators=(",",":"),ensure_ascii=True,allow_nan=False)+"\n").encode()
def strict_json(data):
    def pairs(xs):
        out={}
        for k,v in xs:
            if k in out:raise ValueError("duplicate JSON field")
            out[k]=v
        return out
    return json.loads(data,object_pairs_hook=pairs,parse_constant=lambda _: (_ for _ in ()).throw(ValueError("nonfinite JSON")))
def read(path,limit):
    fd=os.open(path,os.O_RDONLY|os.O_NOFOLLOW|os.O_NONBLOCK)
    with os.fdopen(fd,"rb") as f:
        st=os.fstat(f.fileno())
        if not stat.S_ISREG(st.st_mode) or st.st_size>limit:raise ValueError("invalid input file")
        data=f.read(limit+1)
        if len(data)>limit:raise ValueError("file exceeds limit")
        return data
def write_new(path,data,mode=0o600):
    fd=os.open(path,os.O_WRONLY|os.O_CREAT|os.O_EXCL|os.O_NOFOLLOW,mode)
    with os.fdopen(fd,"wb") as f:
        f.write(data);f.flush();os.fsync(f.fileno())
def sync_dir(path):
    fd=os.open(path,os.O_RDONLY|os.O_DIRECTORY|os.O_NOFOLLOW)
    try:os.fsync(fd)
    finally:os.close(fd)
def key_public(key):
    pub=subprocess.check_output(["openssl","pkey","-in",str(key),"-pubout","-outform","DER"],timeout=30)
    if len(pub)!=44 or not pub.startswith(DER_PREFIX):raise ValueError("Ed25519 key required")
    return pub[12:]
def sign(data,key):
    with tempfile.TemporaryDirectory() as d:
        path=Path(d)/"input";path.write_bytes(data)
        sig=subprocess.check_output(["openssl","pkeyutl","-sign","-rawin","-inkey",str(key),"-in",str(path)],timeout=30)
    if len(sig)!=64:raise ValueError("signature length")
    return sig
def verify_signature(data,sig,pub):
    if len(sig)!=64 or len(pub)!=32:raise ValueError("signature or trust key length")
    with tempfile.TemporaryDirectory() as d:
        p=Path(d);(p/"key").write_bytes(DER_PREFIX+pub);(p/"sig").write_bytes(sig);(p/"data").write_bytes(data)
        r=subprocess.run(["openssl","pkeyutl","-verify","-rawin","-pubin","-keyform","DER","-inkey",str(p/"key"),"-sigfile",str(p/"sig"),"-in",str(p/"data")],capture_output=True,timeout=30)
    if r.returncode:raise ValueError("signature verification failed")
def label(value):
    if not isinstance(value,str) or not re.fullmatch(r"[A-Za-z0-9_.:@-]{1,128}",value):raise ValueError("invalid label")
    return value
def check_elf(data,arch):
    machine={"x86_64":62,"aarch64":183}[arch]
    if len(data)<64 or data[:6]!=b"\x7fELF\x02\x01" or struct.unpack_from("<H",data,18)[0]!=machine:
        raise ValueError("ELF class/architecture mismatch (not OS attestation)")
def policy_review(source,core):
    with tempfile.TemporaryDirectory() as d:
        p=Path(d)/"intent";p.write_bytes(source)
        result=subprocess.check_output([str(core),"compile-policy-source",str(p)],timeout=15)
    review=strict_json(result);intent=review["intent"]
    types={x["subject"]:x["security_type"] for x in intent["types"]}
    pairs=lambda name:{(x["from"],x["to"]) for x in intent[name]}
    if set(types)!=ROLES or pairs("allow")!=ALLOW or not FORBID<=pairs("forbid"):
        raise ValueError("runtime mediation intent must match the five-role lab architecture")
    return review,types
def manifest(data,arch,target,review,types):
    cfg=strict_json(data["runtime.json"])
    return {"schema":"aegis.deployment/v1","mode":"lab_candidate_only","native_qualification":"unverified","target_label":label(target),"arch":arch,"epoch":cfg["epoch"],"type_bindings":[{"role":r,"name":types[r],"id":cfg[r+"_type"]} for r in sorted(ROLES)],"intent_sha256":review["intent_sha256"],"fragment_sha256":review["fragment_sha256"],"artifacts":[{"name":n,"size":len(data[n]),"sha256":digest(data[n])} for n in sorted(ARTIFACTS)]}
def validate_content(data,arch,target,core,pub):
    if arch not in ("x86_64","aarch64"):raise ValueError("unsupported architecture")
    cfg=strict_json(data["runtime.json"])
    if data["policy.bin"]!=encode(cfg):raise ValueError("runtime binary differs from configuration")
    verify_signature(data["policy.bin"],data["policy.sig"],pub)
    review,types=policy_review(data["intent.aegis"],core)
    if data["intent.aegis"]!=review["source"].encode() or data["fragment.secpol"]!=review["fragment"].encode():
        raise ValueError("canonical intent/fragment mismatch")
    if not data["system-policy.bin"]:raise ValueError("empty system policy")
    for n in ("aegis-server","aegis-client"):check_elf(data[n],arch)
    return manifest(data,arch,target,review,types)
def persist(directory,data):
    directory.mkdir(mode=0o700,parents=False,exist_ok=False)
    # A failed write never creates a valid completed bundle. No overwrite or automatic cleanup.
    for name,value in data.items():write_new(directory/name,value,0o700 if name in ("aegis-server","aegis-client") else 0o600)
    sync_dir(directory);sync_dir(directory.parent)
def prepare(config,intent,system_policy,server,client,arch,target,key,output,core):
    cfg=strict_json(read(config,16384));runtime=encode(cfg);pub=key_public(key)
    review,_=policy_review(read(intent,1048576),core)
    data={"runtime.json":canonical(cfg),"intent.aegis":review["source"].encode(),"fragment.secpol":review["fragment"].encode(),"policy.bin":runtime,"policy.sig":sign(runtime,key),"system-policy.bin":read(system_policy,LIMIT),"aegis-server":read(server,LIMIT),"aegis-client":read(client,LIMIT)}
    m=canonical(validate_content(data,arch,target,core,pub))
    data["manifest.json"]=m;data["manifest.sig"]=sign(m,key)
    persist(output,data)
    return {"manifest_sha256":digest(m),"mode":"lab_candidate_only","trust_key_sha256":digest(pub),"activation":False}
def verified(bundle,trust,core):
    if not bundle.is_dir() or bundle.is_symlink():raise ValueError("invalid bundle directory")
    if {p.name for p in bundle.iterdir()}!=set(ARTIFACTS)|{"manifest.json","manifest.sig"}:raise ValueError("unexpected or missing bundle files")
    pub=read(trust,32);raw=read(bundle/"manifest.json",65536);sig=read(bundle/"manifest.sig",64)
    verify_signature(raw,sig,pub);m=strict_json(raw)
    if not isinstance(m,dict) or m.get("schema")!="aegis.deployment/v1":raise ValueError("invalid manifest schema")
    data={n:read(bundle/n,limit) for n,limit in ARTIFACTS.items()}
    rebuilt=validate_content(data,m.get("arch"),m.get("target_label"),core,pub)
    if raw!=canonical(rebuilt):raise ValueError("artifact or manifest mismatch")
    return raw,sig,data,rebuilt
def verify(bundle,trust,core):
    raw,sig,_,m=verified(bundle,trust,core)
    return {"schema":"aegis.deployment-review/v1","mode":"verified_files_not_activation","manifest_sha256":digest(raw),"manifest_hex":raw.hex(),"signature_hex":sig.hex(),"manifest":m,"activation":False}
def stage(bundle,trust,core,output,approved_digest,target):
    raw,sig,data,m=verified(bundle,trust,core)
    if approved_digest!=digest(raw) or target!=m["target_label"]:raise ValueError("explicit manifest digest and target approval required")
    data["manifest.json"]=raw;data["manifest.sig"]=sig
    persist(output,data)
    return {"schema":"aegis.stage-receipt/v1","manifest_sha256":digest(raw),"target_label":target,"epoch":m["epoch"],"mode":"local_copy_only","activation":False}
def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--core",type=Path,default=ROOT/"target/debug/aegis-core")
    sub=p.add_subparsers(dest="action",required=True)
    b=sub.add_parser("prepare")
    for k in ("config","intent","system-policy","server","client","key","output"):b.add_argument("--"+k,type=Path,required=True)
    b.add_argument("--arch",choices=("x86_64","aarch64"),required=True);b.add_argument("--target",required=True)
    for name in ("verify","stage"):
        q=sub.add_parser(name);q.add_argument("--bundle",type=Path,required=True);q.add_argument("--trust",type=Path,required=True)
        if name=="stage":
            q.add_argument("--output",type=Path,required=True);q.add_argument("--approve-manifest",required=True);q.add_argument("--target",required=True)
    a=p.parse_args()
    try:
        if a.action=="prepare":r=prepare(a.config,a.intent,a.system_policy,a.server,a.client,a.arch,a.target,a.key,a.output,a.core)
        elif a.action=="verify":r=verify(a.bundle,a.trust,a.core)
        else:r=stage(a.bundle,a.trust,a.core,a.output,a.approve_manifest,a.target)
        print(json.dumps(r,sort_keys=True))
    except (ValueError,OSError,KeyError,TypeError,subprocess.SubprocessError) as e:p.exit(1,f"deployment refused: {e}\n")
if __name__=="__main__":main()
