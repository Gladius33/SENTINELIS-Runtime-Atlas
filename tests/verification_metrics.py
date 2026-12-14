#!/usr/bin/env python3
"""CI emits measured finite-model results, not native target timing."""
import json
from pathlib import Path
import subprocess
import tempfile
ROOT=Path(__file__).resolve().parents[1]
def run(*args):
    return json.loads(subprocess.check_output(["cargo","run","--quiet","-p","aegis-core","--",*args],cwd=ROOT,timeout=60))
def main():
    report=run("verify-runtime","examples/verification-request.json")
    assert report["verdict"]=="bounded_pass" and report["max_effect_total"]==3
    with tempfile.TemporaryDirectory() as d:
        path=Path(d)/"baseline.json"
        path.write_text(json.dumps({"schema":"aegis.verify/v1","mode":"unmediated_baseline","depth":5,"max_states":50000}))
        baseline=run("verify-runtime",str(path))
    assert baseline["verdict"]=="counterexample" and len(baseline["counterexample"])==3
    c=run("fault-campaign");assert c["passed"]==c["total"]==17
    demo=run("dosing-demo");assert demo["protected_total"]==100 and demo["baseline_total"]==120
    print("G07 finite model:",json.dumps({k:report[k] for k in ("verdict","states","transitions","requested_depth","max_effect_total","max_reserved_total")},sort_keys=True))
    print("G07 baseline:",json.dumps({"verdict":baseline["verdict"],"violated":baseline["violated"],"trace":[r["step"] for r in baseline["counterexample"]]},sort_keys=True))
    print("G07 campaign:",f"{c['passed']}/{c['total']} cases; dosing {demo['accepted']} accepted, {demo['denied']} denied; protected {demo['protected_total']}, baseline {demo['baseline_total']}")
if __name__=="__main__":main()
