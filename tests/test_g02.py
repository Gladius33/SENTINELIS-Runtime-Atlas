import json
from pathlib import Path
import sys
import threading
import unittest
from unittest.mock import patch
from urllib.request import Request,urlopen
from urllib.error import HTTPError
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"scripts"))
from discover import ssh_command,exchange,normalize,coverage
from studio_server import Service,make_server
BASE=b"""AEGIS_INVENTORY_V1
AEGIS_BEGIN system
QNX lab 8.0.0
AEGIS_END system 0
AEGIS_BEGIN version
8.0.0
AEGIS_END version 0
AEGIS_BEGIN capabilities
pidin=available
timeout=unavailable
AEGIS_END capabilities 0
AEGIS_BEGIN system_info
fixture
AEGIS_END system_info 0
AEGIS_BEGIN processes
 pid name
 1 procnto
AEGIS_END processes 0
AEGIS_DONE
"""
CFG=dict(target="qnxuser@127.0.0.1",port=2222,identity="",timeout=10)
class Discovery(unittest.TestCase):
 def test_complete_profile(self):
  s=normalize(BASE,"lab","quick");c=coverage(s)
  self.assertEqual(c["process_rows"],1);self.assertEqual(c["completeness"],"unknown")
  self.assertTrue(any("timeout" in w for w in c["warnings"]))
  with self.assertRaises(ValueError):normalize(BASE,"lab","standard")
  with self.assertRaises(ValueError):normalize(BASE.replace(b"\n8.0.0\n",b"\n7.1.0\n"),"lab","quick")
 def test_ssh_options(self):
  cmd=ssh_command("user@host",22,"","true");self.assertIn("StrictHostKeyChecking=yes",cmd)
  with self.assertRaises(ValueError):ssh_command("user@host;bad",22,"","true")
  with self.assertRaises(ValueError):ssh_command("user@host",True,"","true")
 def test_exchange_caps(self):
  rc,out,err=exchange([sys.executable,"-c","import sys; print(sys.stdin.read()); print('err',file=sys.stderr)"],b"hello",3)
  self.assertEqual(rc,0);self.assertIn(b"hello",out);self.assertIn(b"err",err)
  with self.assertRaises(ValueError):exchange([sys.executable,"-c","print('x'*10000)"],b"",3,100)
  with self.assertRaises(TimeoutError):exchange([sys.executable,"-c","import time;time.sleep(3)"],b"",1)
 def test_review_one_use(self):
  svc=Service();r=svc.dispatch("/api/script/review",{"connection":CFG,"script":"echo test"})
  with self.assertRaises(ValueError):svc.dispatch("/api/script/run",{"ticket":r["ticket"],"approve":False})
  with patch("studio_server.exchange",return_value=(0,b"ok",b"")) as mock:
   result=svc.dispatch("/api/script/run",{"ticket":r["ticket"],"approve":True})
   self.assertEqual(result["effect"],"unknown");self.assertEqual(result["sha256"],r["sha256"])
   self.assertEqual(mock.call_args.args[1],b"echo test")
  with self.assertRaises(ValueError):svc.dispatch("/api/script/run",{"ticket":r["ticket"],"approve":True})
 def test_expiry_and_no_implicit_execute(self):
  svc=Service()
  with patch("studio_server.exchange") as mock:
   r=svc.dispatch("/api/script/review",{"connection":CFG,"script":"echo test"});mock.assert_not_called()
   _,cfg,script,digest=svc.tickets[r["ticket"]];svc.tickets[r["ticket"]]=(0,cfg,script,digest)
   with self.assertRaises(ValueError):svc.dispatch("/api/script/run",{"ticket":r["ticket"],"approve":True})
   mock.assert_not_called()
 def test_http_origin_token_and_discovery(self):
  svc=Service();server=make_server(0,svc);thread=threading.Thread(target=server.serve_forever,daemon=True);thread.start()
  try:
   root=server.origin
   def req(origin,token,host=None):
    headers={"Origin":origin,"X-Aegis-Token":token,"Content-Type":"application/json"}
    if host:headers["Host"]=host
    return Request(root+"/api/discover",data=json.dumps({"connection":CFG,"profile":"quick"}).encode(),headers=headers)
   for request in (req("http://evil.invalid",svc.token),req(root,"bad"),req(root,svc.token,"evil.invalid")):
    with self.assertRaises(HTTPError) as cm:urlopen(request)
    self.assertEqual(cm.exception.code,403)
   with patch("studio_server.collect",return_value=normalize(BASE,"lab","quick")),patch("studio_server.validate_snapshot") as validator:
    with urlopen(req(root,svc.token)) as response:out=json.load(response)
    self.assertEqual(out["coverage"]["process_rows"],1);validator.assert_called_once()
  finally:server.shutdown();server.server_close();thread.join()
if __name__=="__main__":unittest.main()
