#!/usr/bin/env python3
"""Local-only Studio transport. No remote HTTP access, no saved credentials or scripts."""
import argparse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import hashlib
import hmac
import json
import mimetypes
from pathlib import Path
import secrets
import subprocess
import tempfile
import threading
import time
from types import SimpleNamespace
from urllib.parse import urlsplit
from discover import ROOT, PROFILES, collect, coverage, ssh_command, exchange

MAX_BODY=131072
TOPOLOGY_BODY=16*1024*1024+65536
SCRIPT_LIMIT=65536
DIST=ROOT/"studio/dist"
VALIDATOR=ROOT/"target/debug/aegis-core"

def validate_snapshot(s):
    with tempfile.TemporaryDirectory() as tmp:
        path=Path(tmp)/"inventory.json"
        path.write_text(json.dumps(s),encoding="utf-8")
        result=subprocess.run([str(VALIDATOR),"validate-inventory",str(path)],capture_output=True,timeout=5)
        if result.returncode!=0:raise ValueError("Rust inventory validator rejected snapshot")

def rust_projection(operation,*snapshots):
    with tempfile.TemporaryDirectory() as tmp:
        paths=[]
        for i,s in enumerate(snapshots):
            path=Path(tmp)/str(i)
            encoded=json.dumps(s,ensure_ascii=False).encode()
            if len(encoded)>8388608:raise ValueError("inventory too large")
            path.write_bytes(encoded);paths.append(str(path))
        result=subprocess.run([str(VALIDATOR),operation,*paths],capture_output=True,timeout=10)
        if result.returncode!=0:raise ValueError("Rust validation or simulation rejected input: "+result.stderr.decode(errors="replace")[:512])
        if len(result.stdout)>32*1024*1024:raise ValueError("topology output limit")
        return json.loads(result.stdout)

def connection(data):
    if not isinstance(data,dict) or set(data)!={"target","port","identity","timeout"}:raise ValueError("invalid connection fields")
    target,port,identity,timeout=(data[k] for k in ("target","port","identity","timeout"))
    if type(timeout) is not int or not 1<=timeout<=120:raise ValueError("invalid timeout")
    ssh_command(target,port,identity,"true")
    return dict(target=target,port=port,identity=identity,timeout=timeout)

class Service:
    def __init__(self):
        self.token=secrets.token_urlsafe(32)
        self.lock=threading.Lock()
        self.busy=threading.Lock()
        self.tickets={}
    def dispatch(self,path,data):
        if not isinstance(data,dict):raise ValueError("JSON object required")
        compiler={"/api/language/compile":("compile-language","source"),"/api/language/analyze":("analyze-workflow","workflow"),"/api/policy/stage":("stage-policy","policy"),"/api/policy/compile":("compile-policy","source"),"/api/verify/runtime":("verify-runtime","request"),"/api/threat/analyze":("analyze-threat","model"),"/api/runtime/status":("import-status","request"),"/api/evidence/signature":("verify-signed-review","request")}
        if path in compiler:
            operation,key=compiler[path]
            if set(data)!={key}:raise ValueError("invalid compiler request")
            if not self.busy.acquire(blocking=False):raise ValueError("another operation is running")
            try:return rust_projection(operation,data[key])
            finally:self.busy.release()
        if path in ("/api/verify/campaign","/api/verify/dosing"):
            if data:raise ValueError("unexpected campaign input")
            if not self.busy.acquire(blocking=False):raise ValueError("another operation is running")
            try:return rust_projection("fault-campaign" if path.endswith("/campaign") else "dosing-demo")
            finally:self.busy.release()
        if path=="/api/workflow/simulate":
            if set(data)!={"workflow"}:raise ValueError("invalid workflow request")
            if not self.busy.acquire(blocking=False):raise ValueError("another operation is running")
            try:return rust_projection("simulate-workflow",data["workflow"])
            finally:self.busy.release()
        if path in ("/api/topology","/api/topology/diff"):
            if not self.busy.acquire(blocking=False):raise ValueError("another operation is running")
            try:
                if path=="/api/topology" and set(data)=={"snapshot"}:return rust_projection("topology",data["snapshot"])
                if path=="/api/topology/diff" and set(data)=={"before","after"}:return rust_projection("diff",data["before"],data["after"])
                raise ValueError("invalid topology request")
            finally:self.busy.release()
        if path=="/api/discover":
            if set(data)!={"connection","profile"}:raise ValueError("invalid discovery fields")
            cfg=connection(data["connection"]);profile=data["profile"]
            if profile not in PROFILES:raise ValueError("invalid profile")
            if not self.busy.acquire(blocking=False):raise ValueError("another operation is running")
            try:
                s=collect(SimpleNamespace(**cfg,profile=profile))
                validate_snapshot(s)
                return {"snapshot":s,"coverage":coverage(s)}
            finally:self.busy.release()
        if path=="/api/script/review":
            if set(data)!={"connection","script"}:raise ValueError("invalid review fields")
            cfg=connection(data["connection"]);script=data["script"]
            if not isinstance(script,str) or not script.strip() or "\x00" in script or len(script.encode())>SCRIPT_LIMIT:raise ValueError("invalid script size")
            if cfg["timeout"]<5:raise ValueError("script timeout must be at least 5 seconds")
            # Bind exact text and connection settings; ticket expires and is single-use.
            digest=hashlib.sha256(script.encode()).hexdigest()
            ticket=secrets.token_urlsafe(24)
            with self.lock:
                now=time.monotonic()
                self.tickets={k:v for k,v in self.tickets.items() if v[0]>now}
                if len(self.tickets)>=8:raise ValueError("too many pending reviews")
                self.tickets[ticket]=(now+120,cfg,script,digest)
            return {"ticket":ticket,"sha256":digest,"connection":cfg,"expires_seconds":120,"script":script}
        if path=="/api/script/run":
            if set(data)!={"ticket","approve"} or data["approve"] is not True or not isinstance(data["ticket"],str):raise ValueError("explicit approval required")
            if not self.busy.acquire(blocking=False):raise ValueError("another operation is running")
            try:
                with self.lock:review=self.tickets.pop(data["ticket"],None)
                if review is None or review[0]<=time.monotonic():raise ValueError("expired or used approval")
                _,cfg,script,digest=review
                # No arbitrary command construction: only reviewed stdin and fixed numeric deadline.
                seconds=cfg["timeout"]-3
                remote='[ "$(uname -s)" = QNX ] || exit 125; case "$(uname -r)" in 8|8.*) ;; *) exit 125 ;; esac; command -v timeout >/dev/null 2>&1 || exit 125; exec timeout -k 2 '+str(seconds)+' sh -s'
                cmd=ssh_command(cfg["target"],cfg["port"],cfg["identity"],remote)
                rc,out,err=exchange(cmd,script.encode(),cfg["timeout"],limit=262144)
                return {"sha256":digest,"exit_code":rc,"stdout":out.decode(errors="replace"),"stderr":err.decode(errors="replace"),"effect":"unknown","warning":"Exit status does not prove physical effect or descendant termination. Scripts execute with the SSH account's existing privileges."}
            finally:self.busy.release()
        raise ValueError("unknown API")

class Handler(BaseHTTPRequestHandler):
    def log_message(self,*args):pass
    def send_data(self,status,data,content_type,*,timing_frame=False):
        self.send_response(status)
        self.send_header("Content-Type",content_type)
        self.send_header("Content-Length",str(len(data)))
        self.send_header("Cache-Control","no-store")
        self.send_header("X-Content-Type-Options","nosniff")
        self.send_header("Content-Security-Policy",("default-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'self'; connect-src 'none'; form-action 'none'; style-src 'self' 'unsafe-inline'" if timing_frame else "default-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'; connect-src 'self'; style-src 'self' 'unsafe-inline'"))
        self.send_header("Referrer-Policy","no-referrer")
        self.end_headers();self.wfile.write(data)
    def json(self,status,value):self.send_data(status,json.dumps(value,ensure_ascii=False).encode(),"application/json; charset=utf-8")
    def trusted_host(self):
        return self.headers.get("Host")==self.server.origin.removeprefix("http://")
    def do_GET(self):
        if not self.trusted_host():return self.json(403,{"error":"invalid host"})
        path=urlsplit(self.path).path
        if path=="/api/session":return self.json(200,{"token":self.server.service.token})
        if path.startswith("/api/"):return self.json(404,{"error":"unknown API"})
        file=(DIST/("index.html" if path=="/" else path.lstrip("/"))).resolve()
        if not file.is_relative_to(DIST.resolve()) or not file.is_file():return self.json(404,{"error":"not found"})
        return self.send_data(200,file.read_bytes(),mimetypes.guess_type(file)[0] or "application/octet-stream",timing_frame=file.parent==DIST.resolve()/"deadline-inspector" and file.suffix==".html")
    def do_POST(self):
        if not self.trusted_host() or self.headers.get("Origin")!=self.server.origin or not hmac.compare_digest(self.headers.get("X-Aegis-Token",""),self.server.service.token):return self.json(403,{"error":"invalid origin or session"})
        if self.headers.get("Content-Type")!="application/json" or self.headers.get("Transfer-Encoding"):return self.json(415,{"error":"JSON required"})
        try:
            n=int(self.headers.get("Content-Length","0"))
            if not 0<n<=(TOPOLOGY_BODY if self.path in ("/api/topology","/api/topology/diff") else 1048576 if self.path in ("/api/workflow/simulate","/api/language/compile","/api/language/analyze","/api/policy/stage","/api/policy/compile","/api/threat/analyze","/api/verify/runtime","/api/evidence/signature") else MAX_BODY):return self.json(413,{"error":"invalid body size"})
            data=json.loads(self.rfile.read(n))
            self.json(200,self.server.service.dispatch(self.path,data))
        except (ValueError,TypeError,OSError,RuntimeError,TimeoutError,subprocess.TimeoutExpired) as e:self.json(400,{"error":str(e)})
    def setup(self):
        super().setup();self.connection.settimeout(150)

def make_server(port,service=None):
    server=ThreadingHTTPServer(("127.0.0.1",port),Handler)
    server.origin="http://127.0.0.1:"+str(server.server_port)
    server.service=service or Service()
    return server

def main():
    p=argparse.ArgumentParser();p.add_argument("--port",type=int,default=8787);args=p.parse_args()
    if not 1<=args.port<=65535:p.error("invalid port")
    if not (DIST/"index.html").is_file() or not VALIDATOR.is_file():p.error("build Rust core and Studio first")
    with make_server(args.port) as server:
        print("SENTINELIS Runtime Atlas: "+server.origin,flush=True)
        try:server.serve_forever()
        except KeyboardInterrupt:pass
if __name__=="__main__":main()
