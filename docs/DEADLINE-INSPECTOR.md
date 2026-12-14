# Deadline Inspector — integrated module of SENTINELIS Runtime Atlas

The hackathon submission is one project: SENTINELIS Runtime Atlas. Deadline Inspector is its timing/observability module. No second application server, repository checkout or installation is required. The former repository remains historical upstream, not a separate submission.

## Start and use
Build and start Studio as usual: `sh scripts/launch_studio.sh`. Open the same loopback URL and select **Deadline Inspector**, then **Open timing workbench**. The production Studio build copies only an explicit list of HTML/JS UI assets. The embedded sandbox does not grant same-origin DOM access; its document CSP forbids fetch/XHR connections. No uploads, new remote control API or policy activation. The contextual map can follow the active application event by ID. Workflow state stays independent. The English upstream workbench remains English; Studio wrapper is bilingual.

The module includes source-linked real QNX curated 4+4 IPC cycles (0/4 versus 4/4 misses), per-cycle evidence, offline imports and exports. The contextual **End-to-end timing** tab maps correlated application traces onto the declared conveyor nodes. Read the [measured results and limits](../README.md#evidence-and-limits).

Use **Show on map** for an inventory match and **Return to trace** to inspect the event. **Clear timing overlay** keeps the trace available. Compare the SHA-256 of **Export application trace** with the source reference in **Export timing report**. See [event scope](STUDIO-FINAL-POLISH.md).

## Build and test CLI locally
```sh
cargo test --locked --manifest-path modules/deadline-inspector/Cargo.toml
node --test modules/deadline-inspector/tests/ui/*.test.js studio/chain-analysis.test.cjs
cargo run --locked --manifest-path modules/deadline-inspector/Cargo.toml -p di-cli -- deadlines modules/deadline-inspector/examples/deadline-probe.csv
```
For raw decoded QNX trace/CSV association, use the bundled `di` CLI and documented `cycle-match` and `ipc-export` commands. Import their JSON in Studio's timing workbench. No raw private traces are served by Studio. The licensed SDK and QNX tools remain external.

## Native chain probe
With QNX SDP 8 sourced:
```sh
qcc -Vgcc_ntox86_64 -std=c11 -O2 -Wall -Wextra -Werror modules/deadline-inspector/qnx/chain-probe/chain_probe.c -o chain-probe
```
Transfer and execute in the authorized lab using verified SSH as documented in the [QNX codelab](codelab/conveyor.md). Import the resulting application traces in the contextual timing tab. No hardware actuation.

## Provenance
Imported source from [Gladius33/qnx-deadline-inspector](https://github.com/Gladius33/qnx-deadline-inspector) at a4cf3f55119baa48a363f98820c42794c5c1b82e. See the module's UPSTREAM.json, LICENSE, NOTICE and THIRD_PARTY_NOTICES.md. No proprietary QNX binaries, complete private captures, credentials or user-specific paths were copied. The module and the main application retain independent Cargo lockfiles. The dependency review covers both. The upstream inventory records the original import, including validation notes omitted from the source distribution. The bundled UI guide was adapted for this integration.
