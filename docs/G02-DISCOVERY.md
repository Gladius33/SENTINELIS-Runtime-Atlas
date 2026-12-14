# G02 — agentless discovery
Host-only local HTTP server at 127.0.0.1; strict Host and Origin, per-session token, bounded request, no CORS, no persistent credentials, serialized operations. Build the Rust validator first; every live inventory passes through it before presentation. The browser is not an authorization engine. CLI/offline import remains supported.

## Collector
QNX 8 only. POSIX shell probes capability availability, release, system, process names, and (standard) threads, scheduling, channels, abilities, family and network. Deep/industrial/medical/comprehensive add timers, IRQ, limits, affinity, file descriptors, libraries and memory summary. These four profiles currently share a probe set, not distinct sector inference. Default quick. Per-probe timeout where QNX timeout is present; host wall-clock/output caps in all cases. No elevation. SSH host key must already be verified. Local key path optional; no passwords, agent forwarding or SSH user config. Partial visibility explicitly reported; pidin is not atomic. Only process names and probe sections are normalized into graph nodes; IPC relations and stable identities G03. Raw output may contain paths/identifiers; never commit a real capture without review.

Reference: https://www.qnx.com/developers/docs/8.0/com.qnx.doc.neutrino.utilities/topic/p/pidin.html and https://qnx.com/developers/docs/8.0/com.qnx.doc.neutrino.utilities/topic/t/timeout.html

## Custom scripts
Import or paste, review exact bytes and SHA-256 plus connection, approve one time within 120 seconds. Changes invalidate UI review. Remote wrapper checks QNX 8 and requires timeout utility; arbitrary script runs only as configured SSH account, can modify target, no automatic privilege escalation. No claim of read-only or sandboxing. Host cancellation and target timeout do not prove descendant termination; exit status does not establish effect. No automatic execution, reactive workflow integration later. In-memory tickets bounded, no script persistence.

## Qualification
Host tests cover profile framing, QNX release mismatch, strict SSH options, output and deadline caps, review binding, expiry, replay, origin/token/host rejection, and mock HTTP discovery. These are synthetic tests, not QNX execution. Real target profiles require your own authorized lab. See the [runbook](G02-LAB-RUNBOOK.md). No production or clinical use.

Additional CI: all six profiles execute the actual shell collector through a strictly synthetic SSH and QNX utility fixture; a Chromium browser exercises the local HTTP service, Rust validator, rendered graph, inventory download and one-time script workflow. Neither proves target behavior. No real system credentials or network SSH in these tests.
