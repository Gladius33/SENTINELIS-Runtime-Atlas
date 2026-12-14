"""Strict parser for explicitly simulated guest-published inventory."""
import re
KINDS={"site","sector","area","machine","controller","qnx","hmi","sensor","actuator","robot","switch"}
LINKS={"-","Ethernet","PROFINET","IO-Link","4-20 mA","Digital IO","Encoder","FDnet","SPI","UART","EtherCAT","E-bus"}
def enrich_factory(snapshot,section):
    if section["exit_code"]!=0:return
    lines=section["output"].splitlines()
    if not lines or lines[0]!="FACTORY_LAB_V1" or len(lines)>2000:raise ValueError("invalid factory lab framing")
    ids={};serials=set();addresses=set();live=[];root=None
    for line in lines[1:]:
        f=line.split("|")
        if f[0]=="LIVE":
            if len(f)!=5 or not all(re.fullmatch(r"[0-9]{1,10}",v) for v in f[2:]):raise ValueError("invalid factory telemetry")
            live.append(f);continue
        if len(f)!=9 or any(not v or len(v)>128 or any(ord(c)<32 for c in v) for v in f):raise ValueError("invalid factory row")
        id,parent,kind,name,vendor,model,serial,link,address=f
        if not re.fullmatch(r"[a-z0-9-]{1,64}",id) or id in ids or kind not in KINDS or link not in LINKS:raise ValueError("invalid factory identity")
        if kind=="site":
            if root is not None or parent!="-":raise ValueError("invalid factory root")
            root=id
        elif parent not in ids:raise ValueError("factory parent must precede child")
        else:
            allowed={"sector":{"site"},"area":{"sector"},"machine":{"area"}}
            if ids[parent] not in allowed.get(kind,{"machine","robot","qnx","controller"}):raise ValueError("invalid factory hierarchy")
        if serial!="-":
            if serial in serials or not serial.startswith("SIM-"):raise ValueError("invalid simulated serial")
            serials.add(serial)
        if link in {"Ethernet","PROFINET"}:
            if not re.fullmatch(r"192[.]0[.]2[.](?:[1-9]|[1-9][0-9]|1[0-9]{2}|2[0-4][0-9]|25[0-4])",address) or address in addresses:raise ValueError("invalid simulated network address")
            addresses.add(address)
        ids[id]=kind
        snapshot["nodes"].append(dict(node_id="lab:"+id,kind="lab_"+kind,label=name,facet="declared"))
        snapshot["relations"].append(dict(source_id="target" if parent=="-" else "lab:"+parent,target_id="lab:"+id,kind="lab_contains",facet="declared"))
    if root is None:raise ValueError("missing factory site")
    # Containment is distinct from declared connectivity. No inferred kernel rights.
    for node in list(snapshot["nodes"]):
        if node["kind"] not in {"lab_controller","lab_sensor","lab_actuator","lab_hmi","lab_qnx","lab_robot","lab_switch"}:continue
        id=node["node_id"]
        row=next((x.split("|") for x in lines[1:] if x.startswith(id[4:]+"|")),None)
        if row and row[7]!="-":
            snapshot["relations"].append(dict(source_id="lab:"+row[1],target_id=id,kind="lab_network_attachment" if row[7] in {"Ethernet","PROFINET"} else "lab_local_attachment",facet="declared"))
    observed={n["node_id"] for n in snapshot["nodes"] if n["kind"]=="process"}
    seen=set()
    for _,id,pid,tick,value in live:
        if ids.get(id)!="machine" or id in seen:raise ValueError("invalid factory live mapping")
        seen.add(id)
        if "pid:"+pid in observed:
            snapshot["relations"].append(dict(source_id="lab:"+id,target_id="pid:"+pid,kind="lab_runtime_claim",facet="declared"))
