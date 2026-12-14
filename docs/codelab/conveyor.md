# Trace a conveyor deadline on QNX 8.0

[SENTINELIS Runtime Atlas](../../README.md) · Industrial Security & Real-Time Engineering for QNX 8.0

**Time** · About 15 minutes with a ready SDK and guest, or three minutes for the offline exercise.

A presence sensor, a controller and a drive share a 100 ms deadline. Find out whether a delay first appears in one stage or in the time between stages. Finish with a trace, a report and a check that both refer to the same event.

## 1. Open a small plant

From the repository root on Linux, run `sh scripts/launch_studio.sh` and open [Studio](http://127.0.0.1:8787). See the [prerequisites](../../README.md#try-it-on-linux). In **Inventory**, use **Load inventory** with [the synthetic conveyor](../../examples/conveyor.synthetic.json). The map has eight nodes including the target. Open Production, Line one and Conveyor.

Open **Deadline Inspector**, then **Open timing workbench** and **End-to-end timing**. Pick **Synthetic reference** and **Synthetic sensor delay** in turn. The generated totals should be 55 and 115 ms. **Show on map** on the controller selects that stage. Use **Return to trace**. If you have no SDK, use these generated samples and continue at step 4.

## 2. Build a QNX probe

Use an authorized disposable QNX 8.0.0 x86-64 guest under QEMU and a licensed QNX SDP 8 installation on Linux. We used the `gcc_ntox86_64` variant of qcc 12.2.0. In a second terminal at the repository root, adjust the first path, then run the following in Bash.

```sh
. "$HOME/qnx800/qnxsdp-env.sh"
umask 077
out=$(mktemp -d "$HOME/chain-lab.XXXXXXXX")
qcc -Vgcc_ntox86_64 -std=c11 -O2 -Wall -Wextra -Werror \
  modules/deadline-inspector/qnx/chain-probe/chain_probe.c -o "$out/chain-probe"
file "$out/chain-probe"
sha256sum "$out/chain-probe"
```

Expect an x86-64 QNX executable with the QNX loader. Inspect [the source](../../modules/deadline-inspector/qnx/chain-probe/chain_probe.c). One process starts two worker threads, schedules the first release and sends one correlated message through two pipes. The probe reads `CLOCK_MONOTONIC`. Its sleep intervals simulate work. The probe uses no actuator, policy change or privileged device.

### Prepare a disposable QEMU guest

Use an isolated Ubuntu host with QEMU for x86-64, a licensed SDP 8 installation and a separate console. If you already have an approved disposable QNX 8 guest, continue to step 3. For a fresh guest, use a **new directory outside the clone** after sourcing the SDP environment. Inspect the SDK defaults, network settings and console access before starting the VM.

```sh
umask 077
guest=$(mktemp -d "$HOME/atlas-qemu.XXXXXXXX") && cd "$guest" || exit 1
mkqnximage --type=qemu --arch=x86_64 --build
mkqnximage --type=qemu --options
```

Continue only after a successful build and review. Run `mkqnximage --type=qemu --run` from that directory. Check the release and architecture at the guest console with `uname -srm`. Arrange a non-root account and an approved file transfer channel before continuing. Keep the image, keys and credentials private. Shut the guest down cleanly from its console after the exercise.

Consult the [QNX SDP 8 mkqnximage reference](https://qnx.com/developers/docs/8.0/com.qnx.doc.neutrino.utilities/topic/m/mkqnximage.html) for platform requirements. These steps prepare a timing lab. The [runtime experiment](../G06-QNX-LAB.md) also requires a reviewed system policy, dedicated roles and persistent storage.

## 3. Measure on the guest

Use your approved transfer method with a separately verified host identity. Place the executable in a fresh private executable directory on the guest under a non-root lab account. Confirm that `uname -sr` reports QNX 8 and that `openssl dgst -sha256 chain-probe` matches the build. Stop on any mismatch. From that directory run once per case.

```sh
umask 077
chmod 700 chain-probe
./chain-probe baseline > baseline.json
./chain-probe late > late.json
openssl dgst -sha256 baseline.json late.json
```

Check each exit status before proceeding. Copy both JSON files back unchanged and compare their hashes to the guest values. Keep raw files private. A native file should identify `qnx8-application`. A Linux build reports `host-posix`. Keep this distinction when presenting results.

## 4. Follow one event

Use **Import application trace** for each returned JSON file, or reselect the synthetic samples. Read the origin and digest. Export the application trace and timing report for one case and save them in an empty directory as `trace.json` and `report.json`. Run there with Python 3.11 or later.

```sh
python3 - <<'PY'
from pathlib import Path
import hashlib, json
raw = Path("trace.json").read_bytes()
trace = json.loads(raw)
report = json.loads(Path("report.json").read_bytes())
assert hashlib.sha256(raw).hexdigest() == report["source_trace_sha256"]
assert report["status"] in ("pass", "miss")
assert report["run_id"] == trace["run_id"]
end = trace["stages"][-1]["finished_ns"]
elapsed = end - trace["expected_ns"]
assert elapsed == report["global_ns"]
assert (elapsed > trace["global_budget_ns"]) == (report["status"] == "miss")
print(trace["origin"], round(elapsed / 1e6, 3), "ms", report["status"])
PY
```

The calculation starts at the **expected** release. Adding only local durations loses release lateness and transfer gaps. For the sensor, compare finish minus expected release with the 20 ms publication budget. For downstream stages compare finish minus receipt with 30 ms each. A local pass can coexist with a global miss. Under QEMU, report what you actually observe. Scheduling affects the durations.

## 5. Try to disprove the diagnosis

Choose **Missing correlation**, then **Different clocks**. Both generated controls should display **Indeterminate** and clear the previous attribution. The map can still locate equipment by ID. A highlighted delay needs a consistent event and clock. If the projection is missing, verify that the conveyor inventory is loaded and that all three stage IDs match exactly.

The [extended review](../B3-OFFLINE-QUALIFICATION.md) checks repeated measurements independently. The [command authorization exercise](README.md) addresses a separate question about shared budgets. This timing lab supplies no evidence of kernel enforcement or worst-case execution time.
