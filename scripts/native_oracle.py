#!/usr/bin/env python3
"""Independent arithmetic/transcript oracle; source provenance must be reviewed separately."""
import argparse,json,re
from pathlib import Path
from statistics import median
from deployment import read,write_new,canonical
LIMIT=131072
CASES=["guard_initial","actuator_initial","probe_a","probe_b","probe_obs","missing","observe"]+[f"cmd_{i}" for i in range(1,13)]+["replay","guard_final","actuator_final"]
def nums(line,prefix,keys):
    parts=line.split()
    if not parts or parts[0]!=prefix or len(parts)!=len(keys)+1:raise ValueError("invalid row")
    out={}
    for token,k in zip(parts[1:],keys):
        if not re.fullmatch(k+r"=[0-9]{1,20}",token):raise ValueError("invalid row field")
        out[k]=int(token.split("=")[1])
        if out[k]>=2**64:raise ValueError("integer overflow")
    return out
def analyze(raw,epoch):
    lines=raw.decode("ascii").splitlines()
    if not lines or lines[0]!=f"AEGIS_NATIVE_CAMPAIGN_V1 epoch={epoch}" or lines[-1]!="AEGIS_NATIVE_CAMPAIGN_DONE":raise ValueError("incomplete or wrong epoch")
    i=1;rows=[];times=[]
    for case in CASES:
        if i>=len(lines) or lines[i]!="CASE "+case:raise ValueError("missing or reordered case")
        i+=1
        elapsed=None
        if i<len(lines) and lines[i].startswith("AEGIS_IPC_NS "):
            if not re.fullmatch(r"AEGIS_IPC_NS [0-9]{1,12}",lines[i]):raise ValueError("timing format")
            elapsed=int(lines[i].split()[1]);i+=1
        if i+1>=len(lines):raise ValueError("missing case output")
        line=lines[i];end=lines[i+1];i+=2
        if case.startswith("probe_"):
            if line not in ("CONNECT_DENIED errno=1","CONNECT_DENIED errno=13") or end!=f"END {case} 3":raise ValueError("kernel denial gate failed")
            row={"case":case,"verdict":"permission_denial_reported","errno":int(line.split("=")[1])}
        elif case.endswith("_initial") or case.endswith("_final"):
            r=nums(line,"AEGIS_STATUS_V1",("epoch","locked","obs_seq","context","reserved","confirmed","sample_ms","code"))
            expected=0 if case.endswith("_initial") else 100
            if end!=f"END {case} 0" or r["epoch"]!=epoch or r["locked"]!=0 or r["reserved"]!=0 or r["confirmed"]!=expected or r["code"]!=0:raise ValueError("state counter or lock mismatch")
            if case.endswith("_initial") and (r["obs_seq"]!=0 or r["context"]!=0):raise ValueError("fresh epoch required")
            row={"case":case,"status":r}
        else:
            r=nums(line,"REPLY",("code","epoch","token","subject","amount","total"))
            expected_code=4 if case=="missing" else 3 if case=="replay" else 0
            expected_total=100 if case=="replay" else 0
            if case.startswith("cmd_"):
                n=int(case[4:]);expected_code=0 if n<=10 else 6;expected_total=min(n,10)*10
                if n<=10:
                    if r["token"]!=n or r["subject"]!=(n-1)%2 or r["amount"]!=10:raise ValueError("grant mismatch")
                    if elapsed is None:raise ValueError("missing IPC timing")
                    times.append(elapsed)
            if r["epoch"]!=epoch or r["code"]!=expected_code or r["total"]!=expected_total or end!=f"END {case} {0 if expected_code==0 else 6}":raise ValueError(f"{case}: independent result mismatch")
            row={"case":case,"reply":r}
        if elapsed is not None:row["ipc_ns"]=elapsed
        rows.append(row)
    if i!=len(lines)-1:raise ValueError("extra transcript content")
    return {"schema":"aegis.native-oracle/v1","mode":"operator_collected_transcript","verdict":"transcript_consistent","cases":rows,"accepted":10,"denied":2,"guard_confirmed":100,"actuator_reported":100,"timing":{"samples":len(times),"median_ns":median(times),"max_ns":max(times),"scope":"client IPC round-trip; no WCET"},"limitations":["Transcript consistency does not authenticate origin, loaded policy, service code or kernel; compare signed candidate, target identity, policy and process evidence independently.","Ten samples are descriptive only. Recovery, late delivery and restart tests require separate lab evidence."]}
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("transcript",type=Path);p.add_argument("--epoch",type=int,required=True);p.add_argument("--output",type=Path,required=True);a=p.parse_args()
    try:write_new(a.output,canonical(analyze(read(a.transcript,LIMIT),a.epoch)))
    except (ValueError,OSError) as e:p.exit(1,f"oracle refused: {e}\n")
if __name__=="__main__":main()
