# Codelab — From QNX 8 discovery to cumulative command authorization

[SENTINELIS Runtime Atlas](../../README.md) · Industrial Security & Real-Time Engineering for QNX 8.0

For a short exercise with a reproducible map and a QNX 8 timing probe, start with [Trace a conveyor deadline](conveyor.md). The advanced security lab below requires separate approval.

**Advanced experimental protocol. The isolated guest results apply to the simulator. See [current limits](../../README.md#evidence-and-limits).** Audience: engineers familiar with Linux, QNX 8, SSH and security policies. Goal: demonstrate why individually permitted commands require a shared budget and a kernel-mediated path. Disposable QNX 8 guest and integer-counter actuator simulator only.

## Evidence exercise
Load the synthetic demo and declare a role before enrichment. Export inventory and subject draft. Compare the inventory checksum with the draft reference. Select **Use declared subjects**, simulate and check the same source in the exported report. In **Deadline Inspector**, compare the two synthetic cases, then try **Different clocks**. Use an authorized saved conveyor inventory for **Show on map**. [Map and event guide](../STUDIO-FINAL-POLISH.md).

## 1. Host exercise
Build `cargo build --locked -p aegis-core`, then `sh scripts/launch_studio.sh`; open loopback UI. Select Load synthetic demo, enrich and inspect provenance. Declare roles and dependencies. No inferred relation grants access. Compile included industrial example and examine independent subject outcomes. In verification lab run dosing: expected 10 accepted, 2 denied, total 100 instead of hypothetical 120. Run bounded verifier at depth 5 and baseline counterexample, then fault campaign. These are host results, not native evidence.
```sh
target/debug/aegis-core compile-source examples/industrial.aegis
target/debug/aegis-core compile-policy-source examples/runtime-channel-policy.aegis
target/debug/aegis-core verify-runtime examples/verification-request.json
target/debug/aegis-core dosing-demo
target/debug/aegis-core fault-campaign
```
## 2. QNX-specific discovery
Boot licensed QNX 8 guest; confirm SSH host identity out of band. Collect quick/standard with scripts/discover.py and inspect availability and process output against pidin. Do not collect sensitive application data. See [discovery runbook](../G02-LAB-RUNBOOK.md).

## 3. Build native runtime
Source licensed SDP 8 environment, install compatible nightly with rust-src and run `sh qnx/runtime/build.sh`. Record qcc and Rust versions, target tuple, binary digests and errors. C adapter uses native synchronous message passing, security type metadata, timeout and independent actuator channel. No host binary is QNX substitute. References: [security policy language](https://qnx.com/developers/docs/8.0/com.qnx.doc.security.system/topic/manual/secpol_language.html), [secpol_type_id](https://qnx.com/developers/docs/8.0/com.qnx.doc.security.system/topic/secpol_type_id.html), [Rust target support](https://doc.rust-lang.org/stable/rustc/platform-support/nto-qnx.html).

## 4. Review the real boundary
Export five-role fragment. With recovery console and disposable image, administrator integrates into actual base policy, reviews inherited abilities/type transitions, compiles using secpolcompile, activates only reviewed complete policy. Confirm numeric type IDs from installed policy, never fixture IDs. Use dedicated non-root service accounts, protected trust key and independent persistent state directories. Direct controller/observer connection to actuator must fail at kernel; application-only denial insufficient. No universal safe base policy exists for arbitrary images. Follow [native lab acceptance](../G06-QNX-LAB.md).

## 5. Sign, stage and launch
Use actual numeric IDs, fresh epoch, budgets 70/70/shared 100, max command 10, freshness 60000 ms and grant lifetime 1000 ms for interactive lab. Sign offline; provision independent public key. Bind compiled policy and native binaries with deployment.py; verify, explicitly approve digest and target, stage in new directory (G08). No private key leaves host. Check installed bytes and policy separately. Start actuator and guard under exact non-root types; record READY PID/CHID.

## 6. Run and verify
Only after G09 identity review and both READY signals, use the reviewed campaign under an authorized administrator with existing services, actual endpoint/type parameters and fresh counters, as documented in [G09](../G09-QUALIFICATION.md). Preserve stdout, errors and target metadata. Native oracle accepts only the 22 expected cases, including three direct permission denials, ten accepted and two budget-refused commands, replay denial and both reported counters at 100. It parses timing but does not authenticate origin. Compare new results with the separate lab record. Failed gate stops campaign; never retry uncertain command.
```sh
python3 scripts/native_oracle.py transcript.txt --epoch EPOCH --output new-report.json
```
Use new approved epochs for lost acknowledgement, stopped actuator, restart refusal and recovery. Preserve markers and reconcile independently. Import read-only status, verify signed manifest and seal checkpoint using G08 tools. Disconnect Studio and confirm independent operation separately.

## 7. Explain results
Compare bounded host exploration with actual native evidence. Kernel denial proves only tested installed boundary. IPC timing is observed round-trip, not WCET; simulated counter is not physical output. Keep latest checkpoint independently; signature protects exact bytes, not real-world truth. Redact sensitive details before public artifacts. Repeat the acceptance process for each new guest.
