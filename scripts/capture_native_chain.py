#!/usr/bin/env python3
"""Collect original application traces from an already staged QNX lab probe.

Explicit authorization only. No staging, policy changes, physical actuation,
or recovery. Uses the same bounded and host-key-pinned SSH transport as
discovery. A digest check is not remote attestation.
"""
import argparse
from datetime import datetime, timezone
import hashlib
import json
from pathlib import Path, PurePosixPath
import re
import shlex
import sys

from discover import exchange, ssh_command


def digest(data):
    return hashlib.sha256(data).hexdigest()


def capture(args, send=exchange):
    if not args.execute_lab:
        raise ValueError("explicit --execute-lab required")
    if not 1 <= args.pairs <= 20 or not 1 <= args.timeout <= 120:
        raise ValueError("invalid pair count or timeout")
    binary = PurePosixPath(args.remote_probe)
    if not binary.is_absolute() or ".." in binary.parts or not re.fullmatch(
            r"[A-Za-z0-9_./-]+", str(binary)):
        raise ValueError("use an explicit safe absolute probe path")
    if not re.fullmatch(r"[a-f0-9]{64}", args.expected_sha256):
        raise ValueError("invalid expected binary digest")
    cmd = ssh_command(args.target, args.port, args.identity, "sh -s")
    quoted = shlex.quote(str(binary))
    args.output.mkdir(mode=0o700, parents=True, exist_ok=False)
    report = {"schema": "aegis.native-chain-capture/v1",
              "started_utc": datetime.now(timezone.utc).isoformat(),
              "expected_binary_sha256": args.expected_sha256,
              "requested_pairs": args.pairs, "status": "incomplete",
              "samples": [], "checks": []}

    def save(name, data):
        with (args.output / name).open("xb") as f:
            f.write(data)

    def call(name, script, limit=1024*1024):
        rc, out, err = send(cmd, script.encode(), args.timeout, limit)
        save(name + ".stdout", out)
        save(name + ".stderr", err)
        report["checks"].append({"name": name, "exit_code": rc,
                                 "stdout_sha256": digest(out),
                                 "stderr_sha256": digest(err)})
        if rc:
            raise RuntimeError(f"{name}: remote exit {rc}; stop without retry")
        return out

    try:
        # Keep raw identity and independently compare the staged bytes.
        call("guest-before", 'set -eu\n'
             'test "$(uname -s)" = QNX\n'
             'case "$(uname -r)" in 8|8.*) ;; *) exit 1 ;; esac\n'
             'uname -a\nuname -r\nid\n')
        before = call("binary-before", f"set -eu\ntest -f {quoted}\n"
                      f"test -x {quoted}\ncat {quoted}\n", limit=4*1024*1024)
        if digest(before) != args.expected_sha256:
            raise ValueError("staged binary differs from approved digest")
        run_ids = set()
        for i in range(1, args.pairs + 1):
            for mode in ("baseline", "late"):
                name = f"{i:02d}-{mode}"
                data = call(name, 'set -eu\n'
                            'test "$(uname -s)" = QNX\n'
                            'case "$(uname -r)" in 8|8.*) ;; *) exit 1 ;; esac\n'
                            f"exec {quoted} {mode}\n")
                sample = json.loads(data)
                if (not isinstance(sample, dict) or
                    sample.get("schema") != "qnx.chain-trace/v1" or
                    sample.get("origin") != "qnx8-application" or
                    not isinstance(sample.get("run_id"), str) or
                    not sample["run_id"] or sample["run_id"] in run_ids or
                    not sample["run_id"].startswith(mode + "-") or
                    not isinstance(sample.get("stages"), list) or
                    len(sample["stages"]) != 3):
                    raise ValueError(f"{name}: unexpected trace identity or shape")
                run_ids.add(sample["run_id"])
                save(name + ".json", data)
                report["samples"].append({"file": name + ".json", "mode": mode,
                                          "sha256": digest(data),
                                          "run_id": sample["run_id"]})
        after = call("binary-after", f"set -eu\ncat {quoted}\n", limit=4*1024*1024)
        if digest(after) != args.expected_sha256:
            raise ValueError("staged binary changed during collection")
        call("guest-after", 'set -eu\n'
             'test "$(uname -s)" = QNX\n'
             'case "$(uname -r)" in 8|8.*) ;; *) exit 1 ;; esac\n'
             'uname -a\nuname -r\nid\n')
        report["status"] = "collected_not_analyzed"
    except Exception as exc:
        # Preserve partial evidence; error text may contain private paths.
        report["error"] = type(exc).__name__ + ": " + str(exc)
        raise
    finally:
        report["finished_utc"] = datetime.now(timezone.utc).isoformat()
        save("capture.json", (json.dumps(report, indent=2) + "\n").encode())
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("target")
    parser.add_argument("--port", type=int, default=22)
    parser.add_argument("--identity", required=True)
    parser.add_argument("--remote-probe", required=True)
    parser.add_argument("--expected-sha256", required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--pairs", type=int, default=5)
    parser.add_argument("--timeout", type=int, default=30)
    parser.add_argument("--execute-lab", action="store_true")
    args = parser.parse_args()
    try:
        capture(args)
    except Exception as exc:
        parser.exit(1, f"capture stopped: {exc}\n")
    print("Original traces collected; analyze with Studio; no timing verdict asserted.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
