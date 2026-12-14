"""Exercise the Python SSH normalization -> Rust validator boundary on synthetic data."""
from pathlib import Path
import json
import subprocess
import sys
import tempfile

ROOT=Path(__file__).resolve().parents[1]
sys.path.insert(0,str(ROOT/"scripts"))
from discover import normalize

def main():
    expected=json.loads((ROOT/"examples/synthetic-inventory.json").read_text())
    actual=normalize((ROOT/"examples/synthetic-inventory.txt").read_bytes(),"SYNTHETIC-FIXTURE")
    assert actual==expected,"fixture drift"
    with tempfile.TemporaryDirectory() as tmp:
        path=Path(tmp)/"inventory.json"
        path.write_text(json.dumps(actual))
        cmd=["cargo","run","--quiet","-p","aegis-core","--","validate-inventory",str(path)]
        subprocess.run(cmd,cwd=ROOT,check=True)
        actual["relations"].append({"source_id":"target","target_id":"absent","kind":"ipc","facet":"observed"})
        path.write_text(json.dumps(actual))
        rejected=subprocess.run(cmd,cwd=ROOT,capture_output=True,text=True)
        assert rejected.returncode!=0 and "invalid edge" in rejected.stderr, rejected
    print("collector -> Rust contract: valid fixture accepted, dangling edge rejected")
if __name__=="__main__":
    main()
