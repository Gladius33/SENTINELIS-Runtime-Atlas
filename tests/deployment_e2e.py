#!/usr/bin/env python3
"""Integration with actual Rust compiler and real ephemeral Ed25519 keys; synthetic binaries only."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from types import SimpleNamespace
from unittest.mock import patch
ROOT=Path(__file__).resolve().parents[1]
sys.path.insert(0,str(ROOT/"scripts"))
import deployment as d
import evidence as e
import monitor_runtime as monitor
import transfer_stage as remote
class Integration(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        subprocess.run(["cargo","build","-p","aegis-core"],cwd=ROOT,check=True)
    def setUp(self):
        self.tmp=tempfile.TemporaryDirectory();self.addCleanup(self.tmp.cleanup);self.p=Path(self.tmp.name)
        self.key=self.p/"offline.pem";subprocess.run(["openssl","genpkey","-algorithm","ED25519","-out",str(self.key)],check=True)
        self.trust=self.p/"trusted.pub";self.trust.write_bytes(d.key_public(self.key))
        self.core=ROOT/"target/debug/aegis-core"
    def prepare(self,target='lab'):
        # Invented ELF header and policy payload: never QNX binaries or qualification.
        elf=bytearray(64);elf[:6]=b"\x7fELF\x02\x01";elf[18]=62
        for n,b in (("server",elf),("client",elf),("system",b"synthetic system policy only")):(self.p/n).write_bytes(b)
        return d.prepare(ROOT/"examples/runtime-policy.json",ROOT/"examples/runtime-channel-policy.aegis",self.p/"system",self.p/"server",self.p/"client","x86_64",target,self.key,self.p/"bundle",self.core)
    def test_prepare_verify_stage_and_tamper(self):
        r=self.prepare();b=self.p/"bundle";s=self.p/"stage"
        v=d.verify(b,self.trust,self.core);self.assertEqual(v["manifest_sha256"],r["manifest_sha256"])
        self.assertFalse(v["activation"]);self.assertEqual(len(v["manifest"]["artifacts"]),8)
        self.assertNotIn("trust.pub",{p.name for p in b.iterdir()})
        with self.assertRaises(ValueError):d.stage(b,self.trust,self.core,s,"0"*64,"lab")
        with self.assertRaises(ValueError):d.stage(b,self.trust,self.core,s,r["manifest_sha256"],"other")
        self.assertFalse(s.exists())
        receipt=d.stage(b,self.trust,self.core,s,r["manifest_sha256"],"lab");self.assertFalse(receipt["activation"])
        self.assertEqual(d.verify(s,self.trust,self.core)["manifest_sha256"],r["manifest_sha256"])
        with self.assertRaises(FileExistsError):d.stage(b,self.trust,self.core,s,r["manifest_sha256"],"lab")
        (s/"system-policy.bin").write_bytes(b"modified")
        with self.assertRaises(ValueError):d.verify(s,self.trust,self.core)
        (b/"extra").write_bytes(b"unexpected")
        with self.assertRaises(ValueError):d.verify(b,self.trust,self.core)
        (b/"extra").unlink();(b/"aegis-server").unlink();(b/"aegis-server").symlink_to(self.p/"server")
        with self.assertRaises(OSError):d.verify(b,self.trust,self.core)
    def test_wrong_trust_and_wrong_intent(self):
        self.prepare();other=self.p/"other.pem";subprocess.run(["openssl","genpkey","-algorithm","ED25519","-out",str(other)],check=True)
        self.trust.write_bytes(d.key_public(other))
        with self.assertRaises(ValueError):d.verify(self.p/"bundle",self.trust,self.core)
        source=(ROOT/"examples/runtime-channel-policy.aegis").read_bytes().replace(b"forbid controller_a actuator\n",b"")
        with self.assertRaises(ValueError):d.policy_review(source,self.core)
    def test_evidence_checkpoint_truncation_and_artifact_tamper(self):
        j=self.p/"journal";e.init(j,"run-1","a"*64)
        artifact=self.p/"report.json";artifact.write_bytes(b'{"mode":"host_simulation"}')
        first=e.append(j,"verification","host_simulation",artifact)
        initial=(j/"journal.json").read_bytes()
        e.append(j,"operator_review","operator_declared",artifact)
        checkpoint=self.p/"checkpoint";e.seal(j,self.key,checkpoint)
        report=e.verify(j,checkpoint,self.trust);self.assertEqual(report["checkpoint"]["count"],2);self.assertFalse(report["truth_attested"])
        full=(j/"journal.json").read_bytes();(j/"journal.json").write_bytes(initial)
        with self.assertRaises(ValueError):e.verify(j,checkpoint,self.trust)
        (j/"journal.json").write_bytes(full);(j/"objects"/first["artifact_sha256"]).write_bytes(b"tamper")
        with self.assertRaises(ValueError):e.verify(j,checkpoint,self.trust)
    def test_evidence_unsealed_extension_refused(self):
        j=self.p/"journal";e.init(j,"run-2","b"*64);a=self.p/"report";a.write_bytes(b"synthetic")
        e.append(j,"native_lab","operator_declared",a);c=self.p/"checkpoint";e.seal(j,self.key,c)
        e.append(j,"operator_review","operator_declared",a)
        with self.assertRaises(ValueError):e.verify(j,c,self.trust)
    def test_monitor_reports_failure_unknown(self):
        args=SimpleNamespace(client="/lab/aegis-client",pid=42,chid=7,type_id=14,epoch=7,samples=2,interval=1,timeout=5,target="lab@localhost",port=22,identity=None,core=self.core)
        line=b"AEGIS_STATUS_V1 epoch=7 locked=1 obs_seq=2 context=1 reserved=10 confirmed=10 sample_ms=123 code=0\n"
        with patch.object(monitor,"exchange",side_effect=[(0,line,b""),(3,b"",b"")]) as call,patch.object(monitor.time,"sleep"):
            r=monitor.sample(args)
        self.assertEqual(r["samples"][0]["health"],"locked");self.assertEqual(r["samples"][1]["health"],"unknown")
        self.assertTrue(all(c.args[0][-1]=="/lab/aegis-client 42 7 14 7 status 0 0" for c in call.call_args_list))
        args.client="/lab/client;sh";self.assertRaises(ValueError,monitor.sample,args)
    def test_remote_stage_uses_new_directory_and_exact_readback(self):
        r=self.prepare("lab@localhost:22");dest=self.p/"remote"
        args=SimpleNamespace(target="lab@localhost",port=22,identity=None,bundle=self.p/"bundle",trust=self.trust,core=self.core,approve_manifest=r["manifest_sha256"],remote_dir=str(dest),timeout=10)
        def synthetic(cmd,body,timeout,limit=4096):
            # Real POSIX shell in temporary host fixture, NOT target SSH.
            result=subprocess.run(["sh","-c",cmd[-1]],input=body,capture_output=True,timeout=timeout)
            if len(result.stdout)+len(result.stderr)>limit:raise ValueError("output limit")
            return result.returncode,result.stdout,result.stderr
        with patch.object(remote,"exchange",side_effect=synthetic):
            report=remote.transfer(args);self.assertFalse(report["activation"]);self.assertEqual(len(report["files"]),10)
            self.assertEqual(d.verify(dest,self.trust,self.core)["manifest_sha256"],r["manifest_sha256"])
            with self.assertRaises(ValueError):remote.transfer(args)
            args.remote_dir=str(self.p/"bad;command")
            with self.assertRaises(ValueError):remote.transfer(args)
        args.remote_dir=str(self.p/"other")
        def corrupted(cmd,body,timeout,limit=4096):
            rc,out,err=synthetic(cmd,body,timeout,limit)
            if cmd[-1].startswith("cat ") and " > " not in cmd[-1]:out+=b"x"
            return rc,out,err
        with patch.object(remote,"exchange",side_effect=corrupted):
            with self.assertRaises(ValueError):remote.transfer(args)
if __name__=="__main__":unittest.main()
