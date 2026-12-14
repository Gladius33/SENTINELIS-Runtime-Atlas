#!/usr/bin/env python3
"""Bounded local reachable-object review. Print identifiers only, never detected content."""
import json,re,subprocess
from brand_boundary import strip_approved_brand
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
def git(*a):return subprocess.check_output(["git",*a],cwd=ROOT)
def main():
    ids=[x.split()[0] for x in git("rev-list","--objects","--all","--no-object-names").decode().splitlines()]
    if len(ids)>20000:raise SystemExit("history capacity; manual review required")
    patterns=[("restricted_marker",re.compile(b"|".join([b"ops"+b"graph",b"ops"+b"core",b"senti"+b"nelis",b"entitle"+b"ment",b"protected_"+b"payloads"]),re.I)),("private_key",re.compile(rb"-----BEGIN (?:[A-Z0-9 ]+ )?PRIVATE KEY-----")),("github_token",re.compile(rb"(?:gh[pousr]_[A-Za-z0-9]{36,}|github_pat_[A-Za-z0-9_]{50,})")),("cloud_access_key",re.compile(rb"(?:AKIA|ASIA)[A-Z0-9]{16}"))]
    findings=[];count=0;total=0
    for oid in ids:
        kind=git("cat-file","-t",oid).strip()
        if kind!=b"blob":continue
        count+=1;size=int(git("cat-file","-s",oid));total+=size
        if size>1048576 or total>128*1024*1024:raise SystemExit("history blob budget; manual review required")
        data=git("cat-file","blob",oid)
        for label,p in patterns:
            if p.search(strip_approved_brand(data) if label == 'restricted_marker' else data):findings.append({"blob":oid,"rule":label})
    print("G09 history:",json.dumps({"blobs":count,"bytes":total,"findings":findings,"scope":"reachable blobs in fetched refs only; heuristic review, not secrecy proof"},sort_keys=True))
    if findings:raise SystemExit("history findings require review")
if __name__=="__main__":main()
