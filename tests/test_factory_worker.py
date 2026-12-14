import shutil,socket,subprocess,tempfile,time,unittest
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
class FactoryWorkerTest(unittest.TestCase):
    @unittest.skipUnless(shutil.which("cc"),"host C compiler unavailable")
    def test_native_source_on_host(self):
        with tempfile.TemporaryDirectory() as tmp:
            base=Path(tmp);binary=base/"worker"
            subprocess.run(["cc","-std=c11","-Wall","-Wextra","-Werror",str(ROOT/"qnx/lab/factory_worker.c"),"-o",str(binary)],check=True)
            port=None
            for candidate in range(20190,20255):
                try:
                    with socket.socket() as sock:sock.bind(("127.0.0.1",candidate));port=candidate
                    break
                except OSError:continue
            self.assertIsNotNone(port)
            proc=subprocess.Popen([str(binary),tmp,"test",str(port)])
            try:
                for _ in range(30):
                    if (base/"test.live").exists():break
                    time.sleep(.1)
                self.assertTrue((base/"test.live").exists())
                with socket.create_connection(("127.0.0.1",port),timeout=2) as conn:self.assertTrue(conn.recv(160).startswith(b"AEGIS-LAB/1 test "))
                (base/"stop").touch()
                self.assertEqual(proc.wait(timeout=3),0)
                self.assertFalse((base/"test.live").exists())
            finally:
                if proc.poll() is None:proc.kill();proc.wait()
