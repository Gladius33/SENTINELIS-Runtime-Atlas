#!/usr/bin/env python3
"""Dependency inventory and public advisory queries. Unknown is never a clean result."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import urllib.parse
import urllib.request
import urllib.error
import tomllib
ROOT=Path(__file__).resolve().parents[1]
def sha(b):return hashlib.sha256(b).hexdigest()
def json_file(path,v):path.write_text(json.dumps(v,indent=2,sort_keys=True)+"\n")
def purl(ecosystem,name,version):
    return "pkg:"+("cargo" if ecosystem=="crates.io" else "npm")+"/"+urllib.parse.quote(name,safe="/")+"@"+urllib.parse.quote(version,safe="")
def inventory():
    workspaces=[ROOT,ROOT/"modules/deadline-inspector"]
    packages=[];crates=[]
    for workspace in workspaces:
        meta=json.loads(subprocess.check_output(["cargo","metadata","--locked","--format-version","1"],cwd=workspace,timeout=120))
        packages.extend(meta["packages"])
        crates.extend(tomllib.loads((workspace/"Cargo.lock").read_text())["package"])
    node=json.loads((ROOT/"studio/package-lock.json").read_text())["packages"]
    licenses={(p["name"],p["version"]):p.get("license") for p in packages}
    entries={}
    def add(ecosystem,name,version,license,integrity):
        url=purl(ecosystem,name,version)
        if url not in entries:entries[url]={"ecosystem":ecosystem,"name":name,"version":version,"license":license,"integrity":integrity,"purl":url}
    for p in crates:
        if p.get("source","").startswith("registry+"):
            add("crates.io",p["name"],p["version"],licenses.get((p["name"],p["version"])),p.get("checksum"))
        elif "source" in p:raise ValueError("unexpected nonregistry Rust dependency")
    for path,p in node.items():
        if not path:continue
        name=p.get("name") or path.rsplit("node_modules/",1)[-1]
        if not p.get("resolved","").startswith("https://registry.npmjs.org/") or not p.get("integrity"):raise ValueError("unexpected npm source or missing integrity")
        add("npm",name,p["version"],p.get("license"),p["integrity"])
    return [entries[k] for k in sorted(entries)]
def advisory(entries):
    # Only public package names and exact versions, never repository data.
    queries=[{"package":{"ecosystem":p["ecosystem"],"name":p["name"]},"version":p["version"]} for p in entries]
    try:
        req=urllib.request.Request("https://api.osv.dev/v1/querybatch",data=json.dumps({"queries":queries}).encode(),headers={"Content-Type":"application/json"})
        with urllib.request.urlopen(req,timeout=30) as f:raw=f.read(4*1024*1024+1)
        if len(raw)>4*1024*1024:raise ValueError("advisory response limit")
        results=json.loads(raw)["results"]
        if len(results)!=len(entries):raise ValueError("advisory result mismatch")
        if any("next_page_token" in r for r in results):raise ValueError("incomplete advisory results")
        findings=[{"purl":p["purl"],"ids":sorted({v["id"] for v in r.get("vulns",[])})} for p,r in zip(entries,results) if r.get("vulns")]
        return {"status":"findings" if findings else "no_matches","provider":"OSV","queried":len(entries),"findings":findings}
    except (OSError,ValueError,KeyError,TypeError) as e:
        return {"status":"unavailable","provider":"OSV","reason":type(e).__name__,"queried":0,"findings":[]}
def main():
    p=argparse.ArgumentParser();p.add_argument("--output",type=Path,required=True);p.add_argument("--offline",action="store_true");a=p.parse_args()
    entries=inventory();a.output.mkdir(mode=0o700,parents=True,exist_ok=False)
    components=[]
    for e in entries:
        c={"type":"library","bom-ref":e["purl"],"name":e["name"],"version":e["version"],"purl":e["purl"]}
        if e["license"]:
            declared=e["license"]
            expression={"MIT/Apache-2.0":"MIT OR Apache-2.0"}.get(declared,declared)
            c["licenses"]=[{"expression":expression}] if expression not in ("UNLICENSED","SEE LICENSE IN LICENSE") else [{"license":{"name":declared}}]
        components.append(c)
    bom={"bomFormat":"CycloneDX","specVersion":"1.5","version":1,"metadata":{"component":{"type":"application","name":"SENTINELIS Runtime Atlas","version":"0.1.0"}},"components":components}
    json_file(a.output/"sbom.cdx.json",bom)
    missing=[e["purl"] for e in entries if not e["license"]]
    result={"schema":"aegis.dependency-review/v1","scope":"locked public registry dependencies including build/dev/optional target packages; inventory not legal clearance","lock_sha256":{"cargo":sha((ROOT/"Cargo.lock").read_bytes()),"npm":sha((ROOT/"studio/package-lock.json").read_bytes()),"deadline_inspector_cargo":sha((ROOT/"modules/deadline-inspector/Cargo.lock").read_bytes())},"components":entries,"missing_license_metadata":missing,"advisories":advisory(entries) if not a.offline else {"status":"not_requested","findings":[]}}
    json_file(a.output/"dependency-review.json",result)
    print("G09 dependencies:",json.dumps({"count":len(entries),"rust":sum(e["ecosystem"]=="crates.io" for e in entries),"npm":sum(e["ecosystem"]=="npm" for e in entries),"missing_license_metadata":missing,"advisories":result["advisories"],"license_expressions":sorted({e["license"] for e in entries if e["license"]})},sort_keys=True))
if __name__=="__main__":main()
