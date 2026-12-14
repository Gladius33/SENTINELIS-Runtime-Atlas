# User guide — 0.1.0-rc.1
SENTINELIS Runtime Atlas is an offline-capable Linux-hosted security engineering studio and experimental bounded QNX 8 runtime for a simulated industrial process. Host checks run in CI. The runtime has been built for QNX 8. See [current runtime limits](../README.md#evidence-and-limits). No physical control or certification.

[French quick start](G10-DEMARRAGE-FR.md).

Use the top navigation or **Go to** to switch workspaces. Read the [map and evidence guide](STUDIO-FINAL-POLISH.md) before replacing an inventory. Export unsaved declarations before reloading.

## Prerequisites
Existing writable mounted volume (SSD supported; use a Linux filesystem supporting executable permissions and normal POSIX semantics), Linux host, a Git clone of this source tree, Rust/Cargo, Python 3.11+, Node 22+, npm, C compiler, OpenSSL and OpenSSH. Initial dependency downloads require network. Separately licensed QNX 8 SDK, nightly Rust with rust-src, and disposable QNX 8 guest for native qualification. No SDK or VM image is distributed. Keep signing keys separately protected.

## One entry point
Clone on the existing volume and create a report directory outside the clone. From a clean checkout:
```sh
python3 scripts/prepare_rc.py --workspace /absolute/path/to/reports --launch
```
Runs host qualification, produces revision-specific private reports, starts Studio at http://127.0.0.1:8787 until Ctrl-C. No mount changes, system package installation or guest connection by default. Two Cargo jobs by default. Subsequent offline launch: `sh scripts/launch_studio.sh --offline`. No global installation. Port conflicts are reported, not killed. Do not expose HTTP outside loopback.

Optional explicit flags:
- `--sdk-env /absolute/path/to/qnxsdp-env.sh`: source trusted local SDK environment and attempt native compilation; no upload or execution. Read native-build.txt on failure. Successful native build records the exact target and artifact hashes in preparation.json; it does not run them. Install appropriate nightly and rust-src yourself.
- `--target qnxuser@127.0.0.1 --port 2222 --identity /path/to/authorized/key`: quick and standard discovery only; confirm host key independently first. Metadata may be sensitive.
- `--jobs 1`: lower memory usage. `--studio-port PORT`: alternate local port.

## Studio
Start with Load synthetic demo; fictitious inventory, no target required. Or Discover with verified SSH endpoint. Enrich topology; inspect source references, unknowns and process IDs. Declare roles, criticality and dependencies; a role declaration is not a kernel type grant. Export inventory and subject draft. Simulate same-subject branches, compile text or validate graphical edits. Stage channel policy and review all allow/forbid constraints. Verify bounded runtime, compare baseline counterexample, run the 17 simulated faults and industrial dosing demonstration. Threat model recommends review/hold/degrade, never performs physical isolation. Evidence screen verifies a signed document (not its complete file set) and imports reported runtime status. For full signed files and journal verification use G08 CLI. French and English interface, some technical labels/diagnostics remain English.

## Native path
Follow [G06 lab acceptance](G06-QNX-LAB.md), [G08 deployment](G08-EVIDENCE-DEPLOYMENT.md), [G09 qualification](G09-QUALIFICATION.md) and [codelab](codelab/README.md). Inspect complete installed policy, launch dedicated non-root processes with exact types, verify no-bypass and run campaign only in disposable guest. Separate recovery tests require separate epochs. No automatic policy installation or restart. Preserve private reports for review.

## Stop and remove
Ctrl-C stops Studio; native services require approved guest console procedure after reconciliation. No system service installed. Remove only your own clone/build outputs after preserving evidence and stopping services; never delete epoch markers or keys as routine cleanup. No uninstall script removes shared dependencies.

### SDK on a volume with whitespace
Pass a whitespace-free symbolic path to qnxsdp-env.sh; the launcher preserves it rather than resolving it. If the supplied path contains whitespace, preparation uses a private temporary SDK alias. The build refuses whitespace in QNX_HOST, QNX_TARGET or QCC_CONF_PATH before invoking qcc. Native output is streamed to the terminal and retained in native-build.txt. Verify the build in your own SDK environment before use. No SDK relocation or target mutation.
