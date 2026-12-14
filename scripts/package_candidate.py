#!/usr/bin/env python3
"""Deterministic private source candidate, not an open-source distribution or native build."""
import argparse,gzip,hashlib,io,json,re,subprocess,tarfile
from pathlib import Path
from deployment import canonical,write_new,sync_dir
ROOT=Path(__file__).resolve().parents[1]
def git(*args):return subprocess.check_output(["git",*args],cwd=ROOT)
def digest(b):return hashlib.sha256(b).hexdigest()
def build():
    if git("status","--porcelain").strip():raise ValueError("clean checkout required")
    revision=git("rev-parse","HEAD").decode().strip()
    entries=git("ls-tree","-r","-z",revision).split(b"\0")
    manifest=[];archive=io.BytesIO();total=0
    with gzip.GzipFile(fileobj=archive,mode="wb",filename="",mtime=0) as zipped:
        with tarfile.open(fileobj=zipped,mode="w",format=tarfile.PAX_FORMAT) as tar:
            for entry in entries:
                if not entry:continue
                meta,path=entry.split(b"\t",1);mode,kind,oid=meta.decode().split();name=path.decode("utf-8")
                if kind!="blob" or mode not in ("100644","100755") or not re.fullmatch(r"[A-Za-z0-9_./-]+",name) or any(x in (".","..","") for x in name.split("/")):raise ValueError("unapproved tree entry")
                if name.startswith(("private/","local/","captures/","target/","studio/node_modules/","studio/dist/")) or Path(name).suffix in (".pem",".key",".p12",".pfx",".kev",".ifs",".qcow2"):raise ValueError("unapproved source artifact")
                data=git("cat-file","blob",oid);total+=len(data)
                if len(data)>1048576 or total>32*1024*1024:raise ValueError("archive capacity")
                data.decode("utf-8")
                item=tarfile.TarInfo("aegis-qnx/"+name);item.size=len(data);item.mode=0o755 if mode=="100755" else 0o644;item.mtime=0;item.uid=item.gid=0;item.uname=item.gname=""
                tar.addfile(item,io.BytesIO(data))
                manifest.append({"path":name,"size":len(data),"mode":mode,"sha256":digest(data)})
    payload=archive.getvalue()
    return payload,{"schema":"aegis.private-source-candidate/v1","version":"0.1.0-rc.1","revision":revision,"archive_sha256":digest(payload),"files":manifest,"native_qualification":"not_run","license_approval":"pending","publication":"not_authorized"}
def verify(payload,manifest):
    if digest(payload)!=manifest["archive_sha256"]:raise ValueError("archive digest mismatch")
    expected={"aegis-qnx/"+x["path"]:x for x in manifest["files"]}
    with tarfile.open(fileobj=io.BytesIO(payload),mode="r:gz") as tar:
        seen=set()
        for item in tar:
            if not item.isfile() or item.name not in expected or item.name in seen:raise ValueError("unexpected archive entry")
            x=expected[item.name];data=tar.extractfile(item).read()
            if item.size!=x["size"] or digest(data)!=x["sha256"] or item.mode!=(0o755 if x["mode"]=="100755" else 0o644):raise ValueError("file mismatch")
            seen.add(item.name)
        if seen!=set(expected):raise ValueError("missing archive entry")
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("--output",type=Path,required=True);a=p.parse_args()
    try:
        payload,m=build();verify(payload,m)
        second,m2=build()
        if second!=payload or m2!=m:raise ValueError("nonreproducible candidate")
        a.output.mkdir(mode=0o700,exist_ok=False)
        write_new(a.output/"aegis-qnx-0.1.0-rc.1-source.tar.gz",payload);write_new(a.output/"source-manifest.json",canonical(m));sync_dir(a.output)
        print("G10 private candidate:",json.dumps({"revision":m["revision"],"files":len(m["files"]),"archive_sha256":m["archive_sha256"],"bytes":len(payload),"reproducible":True,"native_qualification":"not_run","publication":"not_authorized"}))
    except (ValueError,OSError,subprocess.SubprocessError) as e:p.exit(1,f"candidate refused: {e}\n")
if __name__=="__main__":main()
