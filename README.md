# SENTINELIS Runtime Atlas — Industrial Security & Real-Time Engineering for QNX 8.0

[French documentation](README.fr.md)

**Author and project lead:** Sébastien TOUILLEUX  
**License:** [Apache-2.0](LICENSE) · **Platform:** Linux host / QNX 8.0 target

## Overview

SENTINELIS Runtime Atlas is an open-source industrial security and real-time engineering platform for QNX 8.0. It connects system discovery, interactive industrial topology, deadline investigation, security policy review and evidence-based runtime qualification in one local engineering workspace. **Deadline Inspector** is integrated into the application.

A conveyor has 100 ms to respond. Its controller and drive can both finish on time while the line misses its deadline. **Which stage should the engineer investigate first?** And can two individually authorized controllers exceed a shared process budget? Runtime Atlas addresses both questions with traceable engineering evidence.

The lab release is **0.1.0-rc.1**. The Rust crates and Studio package declare **0.1.0**. Start with the [user guide](docs/G10-USER-GUIDE.md) or go directly to the [QNX 8 conveyor codelab](docs/codelab/conveyor.md).

### Capabilities

- **Discover and understand:** collect bounded observations from authorized QNX targets, separate observed processes and sockets from declared assets, and explore relationships through an interactive industrial map.
- **Diagnose real-time behavior:** correlate application events, compare local and end-to-end deadlines, project observed delays onto the topology, and report uncertainty when correlation or clock evidence is insufficient.
- **Review security boundaries:** model dependencies, workflows and threat scenarios; compile channel-policy intent for review without automatically activating system policies.
- **Mediate cumulative effects:** evaluate shared command budgets with the host model and the separately qualified experimental QNX runtime.
- **Preserve evidence:** import and export original trace bytes, review SHA-256 digests and Ed25519 signatures, and reproduce checks independently.

### Real-world engineering scope

The engineering workspace is suitable for authorized development, laboratory investigations, integration testing and evaluation of QNX systems. The demonstrated native runtime is a simulated-actuator implementation qualified on an isolated QNX 8 guest. Adapting it to a physical process requires a separate integration, hazard analysis, target-specific security and timing qualification, and operational acceptance. The software does not claim safety certification, production readiness for safety-critical control, a worst-case execution-time guarantee or proven durability under abrupt power loss.

The long-term direction is to extend the platform to real industrial integration and broader target configurations while preserving the explicit evidence and authorization boundaries. It controls no physical equipment in the supplied demonstrations.

The `aegis-*` executable names, policy types, protocol identifiers and schemas preserve compatibility with recorded evidence. Build the host executable and web assets together from this source tree.

## Try it on Linux

Use Git, a recent stable Rust toolchain with Cargo, Python 3.11 or later, Node.js 22 with npm, a C compiler and a modern browser. OpenSSL and OpenSSH are needed for signing exercises and authorized guest access. The first build downloads dependencies. Run from the repository root.

```sh
sh scripts/launch_studio.sh
```

Open [Studio on loopback](http://127.0.0.1:8787). Stop with Ctrl+C. After a successful build, `sh scripts/launch_studio.sh --offline` reuses the built core and UI. To choose another free local port, append `--port 8877`. Leave the server on loopback.

### A three-minute investigation without a guest

1. Under **Inventory**, use **Load inventory** to open [conveyor.synthetic.json](examples/conveyor.synthetic.json). It declares eight nodes including the target, with ten relations. This small fictional site has the same three stage identifiers as the timing examples.
2. Open **Deadline Inspector → Open timing workbench → End-to-end timing**. Choose **Synthetic reference**. Read 55 ms against 100 ms. Now select **Synthetic sensor delay**. The chain takes 115 ms. The two downstream stages still meet their own budgets.
3. Choose **Show on map** on the controller. Inspect the event and the first observed delay on the sensor. Choose **Return to trace**, then **Different clocks**. An indeterminate result prevents attribution across incompatible clocks.
4. Under **QNX policy**, paste the contents of [the five-role example](examples/runtime-channel-policy.aegis) into **Policy source** and choose **Compile policy source**. Inspect the four allowed connections and the three direct paths that must be forbidden. The export is a review fragment.
5. Under **Verification**, choose **Run dosing demo**. Two controllers request twelve ten-unit doses. The host model accepts ten and refuses two, keeping the total at 100. The unmediated 120 is an arithmetic comparison.

The [QNX 8 codelab](docs/codelab/conveyor.md) shows how to build a probe, import your own measurements and verify an export. No confidential laboratory capture or vendor image is needed to explore the application.

## How it fits together

| Layer | Responsibility |
| --- | --- |
| [QNX collector](collectors/qnx-inventory.sh) and [Python importer](scripts/discover.py) | Gather bounded observations from an authorized target over SSH and preserve visibility limits. |
| [Rust core](crates/aegis-core/src) and [local HTTP service](scripts/studio_server.py) | Validate inventory, simulate workflows, analyze dependencies and check policy intent. |
| [Studio](studio/src) and [Deadline Inspector](modules/deadline-inspector) | Navigate equipment, process and socket evidence. Correlate timestamps, project an event onto the map and export reports tied to input bytes. |
| [Timing probe](modules/deadline-inspector/qnx/chain-probe/chain_probe.c) | Measure a simulated event with a monotonic clock and two real POSIX pipe handoffs in a QNX process. |
| [Experimental runtime](qnx/runtime) and [Rust state machine](crates/aegis-runtime) | Use QNX channel identities, synchronous messaging and a signed configuration to mediate simulated commands. |

A topology edge can be declared, observed or inferred. None grants access automatically. The policy editor captures intent separately from a full QNX system policy. The proposed Guard is the only application role allowed to reach the simulated actuator. Each controller has a budget of 70, both share 100, and no command may exceed 10. Native isolation requires a loaded, approved policy and permission failures against a live channel.

## QNX 8 build and test paths

The lab used QNX SDP 8, `qcc` with `gcc_ntox86_64` 12.2.0 and QNX 8.0.0 x86-64 on QEMU/KVM. The host UI runs independently of the SDK. With your own licensed installation, use a trusted environment script through a path without spaces.

```sh
. "$HOME/qnx800/qnxsdp-env.sh"  # adjust for your installation
out=$(mktemp -d "$HOME/chain-lab.XXXXXXXX")
qcc -Vgcc_ntox86_64 -std=c11 -O2 -Wall -Wextra -Werror \
  modules/deadline-inspector/qnx/chain-probe/chain_probe.c -o "$out/chain-probe"
```

For the optional runtime build, install a compatible nightly with `rust-src`. The tested toolchain exposes `x86_64-pc-qnx`. The build script checks the tuple and uses locked dependencies.

```sh
rustup component add rust-src --toolchain nightly
AEGIS_QNX_RUST_TARGET=x86_64-pc-qnx sh qnx/runtime/build.sh
```

For an isolated guest, follow the [QEMU setup](docs/codelab/conveyor.md#prepare-a-disposable-qemu-guest). See the [discovery guide](docs/G02-LAB-RUNBOOK.md), [native runtime protocol](docs/G06-QNX-LAB.md) and [offline signing procedure](docs/G08-EVIDENCE-DEPLOYMENT.md). Use a disposable guest, an independent recovery console and verified host keys. No step above loads a policy or starts the runtime.

## Evidence and limits

| Source | What was demonstrated |
| --- | --- |
| QNX inventory, archived Studio acceptance | One guest hosted six logical systems. The snapshot had 332 nodes and 576 relations, with 281 declared industrial elements, 25 observed simulation workers and 94 industrial TCP listeners. Process visibility was partial. The library probe returned 30 diagnostics despite exit status 0. |
| Recorded QNX application timing | In ten pairs, all ten reference events met 100 ms and all ten deliberately delayed events missed it. The controller and drive stayed within local limits. Two edited offline controls yielded indeterminate results. |
| Host tests | The budget example, fault model, bounded exploration, signing checks and synthetic browser fixtures are reproducible locally. |
| QNX kernel isolation | In a dedicated QNX 8 x86-64 guest, both controllers and the observer received EPERM on the live simulator channel. The Guard role reached that same endpoint before and after the checks. The installed policy was immutable and all five identities were non-root. |
| QNX budget and recovery | The independent oracle verified 22 cases. Of twelve requests for 10 units, ten succeeded and two exceeded the shared budget. Guard and simulator each reported 100 with zero reserved. An autonomous run repeated the result. In a separate timeout test the Guard locked with 10 reserved. After reconciliation, a fresh signed epoch accepted a new request. |
| Scope and limits | The [lab record](docs/G09-QUALIFICATION.md) covers a simulated counter on one QEMU configuration. Review the [QNX6 storage conditions](docs/EPOCH-PERSISTENCE.md) and [residual SDK linker warning](docs/NATIVE-ELF.md). |

The lab used a real QNX 8.0.0 guest under QEMU/KVM. See the [Studio walkthrough](docs/STUDIO-FINAL-POLISH.md), [offline trace checks](docs/B3-OFFLINE-QUALIFICATION.md) and [curated QNX IPC excerpts](modules/deadline-inspector/fixtures/traceprinter/qnx8-ipc-excerpts-provenance.md). Timing data came from a separate simulated application experiment. The IDs associate stages with equipment. They do not prove physical causality, worst-case latency or industrial safety. An import reports provenance supplied by the file. A digest lets another reviewer check the same bytes.

## Reproduce the checks

```sh
cargo test --locked --workspace
cargo test --locked --manifest-path modules/deadline-inspector/Cargo.toml
python3 -m unittest discover -s tests
node --test modules/deadline-inspector/tests/ui/*.test.js studio/chain-analysis.test.cjs studio/tests/*.test.mjs
```

After building Studio, run `cd studio`, `npx playwright install chromium` and `node tests/discovery-browser.mjs` on a host with Chromium dependencies and free loopback port 18787. This regression uses simulated target responses. [Host qualification](docs/G09-QUALIFICATION.md) covers the extended checks. Additional [offline tools](docs/B3-OFFLINE-QUALIFICATION.md) review separately acquired evidence.

## Authorship and origins

Created and led by **Sébastien TOUILLEUX**. See [AUTHORS.md](AUTHORS.md) and [NOTICE](NOTICE) for attribution. The project builds on earlier author-developed audit and interface components. Work during the contest integrated QNX inventory, industrial navigation, timing projection, policy review, signed runtime preparation and regression tests in one workspace. Deadline Inspector retains its [license](modules/deadline-inspector/LICENSE), [notice](modules/deadline-inspector/NOTICE) and [third-party notices](modules/deadline-inspector/THIRD_PARTY_NOTICES.md).

## License

The original Runtime Atlas contributions in this source tree are licensed under the [Apache License 2.0](LICENSE). See [NOTICE](NOTICE) and [third-party notices](THIRD_PARTY_NOTICES.md). QNX software, images, trademarks and third-party components remain subject to their own terms. Obtain the QNX tools separately. This source package excludes the SDK, VM images, confidential laboratory inventories and signing keys.

The [publication review](docs/PUBLICATION-GATE.md) and [security guidance](SECURITY.md) describe the separate checks for publication and deployment.
