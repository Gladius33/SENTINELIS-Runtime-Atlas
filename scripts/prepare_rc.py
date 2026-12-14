#!/usr/bin/env python3
"""Private RC lab preparation; no target installation or policy activation."""
import argparse,datetime,hashlib,json,os,shutil,subprocess,sys,tempfile
from contextlib import contextmanager
from pathlib import Path
from deployment import canonical,write_new,sync_dir
from discover import collect,coverage,ssh_command
ROOT=Path(__file__).resolve().parents[1]
def cmd(*args):return subprocess.check_output(args,cwd=ROOT,timeout=30).decode().strip()
def preflight(workspace):
    if os.geteuid()==0:raise ValueError("run as normal user, not root")
    if workspace.is_symlink() or not workspace.is_dir():raise ValueError("select existing writable report directory")
    base=workspace.resolve()
    if base==ROOT or ROOT in base.parents:raise ValueError("report workspace must be outside checkout")
    if not os.access(base,os.W_OK|os.X_OK):raise ValueError("workspace not writable")
    if min(shutil.disk_usage(base).free,shutil.disk_usage(ROOT).free)<2*1024**3:raise ValueError("at least 2 GiB free required; builds may require more")
    if sys.version_info<(3,11):raise ValueError("Python 3.11+ required")
    for tool in ("git","cargo","rustc","node","npm","cc","openssl","ssh","sh"):
        if not shutil.which(tool):raise ValueError("missing tool: "+tool)
    if int(cmd("node","-p","process.versions.node.split('.')[0]"))<22:raise ValueError("Node 22+ required")
    if cmd("git","status","--porcelain"):raise ValueError("clean checkout required")
    return base
def lexical_sdk_path(path):
    # abspath normalizes relative components but does not dereference the SSD alias.
    return Path(os.path.abspath(path.expanduser()))

@contextmanager
def sdk_source_path(sdk):
    sdk=lexical_sdk_path(sdk)
    if not any(c.isspace() for c in str(sdk)):
        yield sdk
        return
    # Some QNX compiler configurations split paths containing whitespace.
    # A private temporary alias avoids moving or copying the installed SDK.
    with tempfile.TemporaryDirectory(prefix="aegis-qnx-sdk-",dir="/tmp") as tmp:
        alias=Path(tmp)/"sdk"
        alias.symlink_to(sdk.parent.resolve(),target_is_directory=True)
        candidate=alias/sdk.name
        if any(c.isspace() for c in str(candidate)):raise ValueError("SDK environment filename must not contain whitespace")
        yield candidate

def build_native(sdk,out,env):
    # The build script reports the exact target and paths, after qcc succeeds.
    log_path=out/"native-build.txt"
    with sdk_source_path(sdk) as source, log_path.open("xb") as log:
        with subprocess.Popen(["bash","-c",'set -e; source "$1"; unset CARGO_TARGET_DIR CARGO_ENCODED_RUSTFLAGS; exec sh qnx/runtime/build.sh',"aegis-sdk",str(source)],cwd=ROOT,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT) as proc:
            for line in proc.stdout:
                log.write(line);log.flush()
                print(line.decode("utf-8",errors="replace"),end="",flush=True)
            rc=proc.wait()
    if rc:return None
    with log_path.open("rb") as f:
        f.seek(max(0,log_path.stat().st_size-16384));tail=f.read().decode("utf-8",errors="replace")
    matches=[line.removeprefix("AEGIS_NATIVE_OUTPUT=") for line in tail.splitlines() if line.startswith("AEGIS_NATIVE_OUTPUT=")]
    if len(matches)!=1:raise RuntimeError("native build output marker missing or ambiguous")
    rel=Path(matches[0])
    if len(rel.parts)!=3 or rel.parts[0]!="target" or rel.parts[2]!="release" or rel.parts[1] not in ("x86_64-pc-qnx","aarch64-unknown-qnx","x86_64-pc-nto-qnx800","aarch64-unknown-nto-qnx800"):raise ValueError("unexpected native output path")
    records=[]
    for name in ("aegis-server","aegis-client"):
        path=ROOT/rel/name
        if not path.is_file() or path.is_symlink():raise ValueError("missing native artifact")
        h=hashlib.sha256()
        with path.open("rb") as f:
            for chunk in iter(lambda:f.read(65536),b""):h.update(chunk)
        records.append({"path":str(rel/name),"sha256":h.hexdigest(),"size":path.stat().st_size})
    return {"target":rel.parts[1],"artifacts":records}
def run(args):
    workspace=preflight(args.workspace)
    sdk=lexical_sdk_path(args.sdk_env) if args.sdk_env else None
    if sdk and (not sdk.is_file() or not shutil.which("bash") or not shutil.which("rustup")):raise ValueError("valid trusted local SDK environment, bash and rustup required")
    if args.target:ssh_command(args.target,args.port,args.identity,"true")
    elif args.identity:raise ValueError("identity requires explicit target")
    name="aegis-rc-"+datetime.datetime.now(datetime.timezone.utc).strftime("%Y%m%dT%H%M%SZ")+"-"+cmd("git","rev-parse","--short=12","HEAD")
    out=workspace/name;out.mkdir(mode=0o700,exist_ok=False)
    print("Private lab reports: "+str(out),flush=True)
    env=os.environ.copy()
    for k in ("CARGO_ENCODED_RUSTFLAGS","CARGO_TARGET_DIR"):env.pop(k,None)
    env["RUSTFLAGS"]='--cfg curve25519_dalek_backend="serial"';env["CARGO_BUILD_JOBS"]=str(args.jobs)
    subprocess.run(["sh","scripts/qualify_host.sh",str(out/"host")],cwd=ROOT,env=env,check=True)
    result={"schema":"aegis.rc-preparation/v1","revision":cmd("git","rev-parse","HEAD"),"host":"checks_completed","native_build":"not_requested","native_execution":"not_run","kernel_enforcement":"not_verified","discovery":"not_requested","public_release":"blocked_pending_review","activation":False}
    if args.target:
        captures=out/"captures";captures.mkdir(mode=0o700)
        for profile in ("quick","standard"):
            args.profile=profile;args.timeout=60 if profile=="quick" else 120
            snapshot=collect(args);file=captures/(profile+".json")
            write_new(file,canonical(snapshot))
            subprocess.run([str(ROOT/"target/debug/aegis-core"),"validate-inventory",str(file)],check=True)
            write_new(captures/(profile+"-coverage.json"),canonical(coverage(snapshot)))
        sync_dir(captures);result["discovery"]="captures_collected_review_required"
    if sdk:
        native=build_native(sdk,out,env)
        result["native_build"]="sdk_build_completed_target_not_run" if native is not None else "failed"
        if native is None:
            write_new(out/"preparation.json",canonical(result));sync_dir(out)
            raise RuntimeError("native build failed; preserve native-build.txt, no target activation")
        result["native_artifacts"]=native
    write_new(out/"preparation.json",canonical(result));sync_dir(out)
    print(json.dumps(result,indent=2),flush=True)
    print("Read docs/G10-USER-GUIDE.md and docs/codelab/README.md. No target installation performed.",flush=True)
    if args.launch:subprocess.run(["sh","scripts/launch_studio.sh","--offline","--port",str(args.studio_port)],cwd=ROOT,env=env,check=True)
def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--workspace",type=Path,required=True,help="Existing owner-controlled directory outside checkout")
    p.add_argument("--sdk-env",type=Path,help="Optional trusted local qnxsdp-env.sh, native build only")
    p.add_argument("--target",help="Optional authorized QNX SSH user@host; pre-verified host key required")
    p.add_argument("--port",type=int,default=22);p.add_argument("--identity")
    p.add_argument("--jobs",type=int,choices=(1,2,3,4),default=2)
    p.add_argument("--launch",action="store_true");p.add_argument("--studio-port",type=int,default=8787)
    a=p.parse_args()
    if not 1<=a.studio_port<=65535:p.error("invalid Studio port")
    try:run(a)
    except (ValueError,OSError,RuntimeError,subprocess.SubprocessError,TimeoutError) as e:p.exit(1,f"preparation incomplete: {e}\n")
if __name__=="__main__":main()
