#!/usr/bin/env python3
from pathlib import Path
import subprocess
import tempfile
ROOT=Path(__file__).resolve().parents[1]
def main():
    with tempfile.TemporaryDirectory() as tmp:
        d=Path(tmp);key=d/"ephemeral.pem";out=d/"signed"
        subprocess.run(["openssl","genpkey","-algorithm","ED25519","-out",str(key)],check=True)
        subprocess.run(["python3",str(ROOT/"scripts/sign_runtime_policy.py"),str(ROOT/"examples/runtime-policy.json"),"--signing-key",str(key),"--output",str(out)],check=True)
        exe=d/"abi"
        subprocess.run(["cc","-std=c11","-Wall","-Wextra","-Werror","-I",str(ROOT/"qnx/runtime"),str(ROOT/"tests/runtime_abi.c"),str(ROOT/"target/release/libaegis_runtime_ffi.a"),"-ldl","-lpthread","-lm","-o",str(exe)],check=True)
        args=[str(out/f) for f in ("policy.bin","trust.pub","policy.sig")]
        subprocess.run([str(exe),*args],check=True)
        mock=d/"mock-adapter";state=d/"epoch-state";state.mkdir(mode=0o700)
        common=["cc","-D_POSIX_C_SOURCE=200809L","-std=c11","-Wall","-Wextra","-Werror","-I",str(ROOT/"qnx/runtime"),"-I",str(ROOT/"tests/mock-qnx")]
        subprocess.run([*common,"-fsyntax-only",str(ROOT/"qnx/runtime/client.c")],check=True)
        subprocess.run([*common,str(ROOT/"tests/runtime_adapter_mock.c"),str(ROOT/"target/release/libaegis_runtime_ffi.a"),"-ldl","-lpthread","-lm","-o",str(mock)],check=True)
        subprocess.run([str(mock),*args,str(state)],check=True)
if __name__=="__main__":main()
