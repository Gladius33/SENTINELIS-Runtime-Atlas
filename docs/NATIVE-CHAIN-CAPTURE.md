# Native application timing capture — B3

This is an isolated application-level experiment: one process, three logical
stages, two worker threads, actual POSIX pipe handoffs and CLOCK_MONOTONIC
timestamps on the QNX target. The computation delay and actuator effect are
simulated. It is not physical actuation, hardware bus emulation, kernel trace
correlation, WCET analysis or native policy enforcement.

Prerequisites: a licensed SDK, a healthy disposable QNX 8 guest, explicit
operator approval and a pinned SSH host key. Confirm guest health and independent console access before measurement. Do not disturb running industrial workers or
change policies.

From the integrated checkout, source the licensed SDK using its supported
environment setup. Compile into a new private report directory outside Git:

    qcc -Vgcc_ntox86_64 -std=c11 -O2 -Wall -Wextra -Werror \
      modules/deadline-inspector/qnx/chain-probe/chain_probe.c \
      -o "$REPORT_DIR/chain-probe"
    file "$REPORT_DIR/chain-probe"
    sha256sum "$REPORT_DIR/chain-probe"

Review the native binary and transfer it separately, using the existing
authorized SSH method, into a new dedicated guest directory owned by the
authorized lab account. Do not overwrite an existing binary. Verify the
exact remote path and expected digest. The capture helper does not stage
or build anything. Set the shell variables below from the approved lab
configuration and choose a new output directory outside Git.

    umask 077
    python3 scripts/capture_native_chain.py "$QNX_SSH_TARGET" \
      --port "$QNX_SSH_PORT" --identity "$QNX_SSH_KEY" \
      --remote-probe "$REMOTE_PROBE" \
      --expected-sha256 "$PROBE_SHA256" --pairs 5 \
      --output "$REPORT_DIR/native-chain" --execute-lab

The helper checks QNX 8 identification, copies the approved executable bytes
back for digest comparison before and after the measurements, executes
bounded alternating baseline/late runs, and records raw stdout, stderr,
return codes, unique run IDs, and exact trace hashes. This comparison is
not remote attestation and cannot exclude changes between observations.
It stops on a transport or validation failure without retrying. Host
timeout does not prove remote completion. Keep all output private; the
raw binary is included in the before/after stdout files, not in Git.

Import each original JSON in Studio's End-to-end timing tab. Export the
analysis reports and compare source_trace_sha256 with raw file hashes.
Record each stage's local duration/budget, sensor publication, handoff
gaps, global duration/deadline, observed first local violation, and
downstream context. Report all runs, not just favorable ones. For a
nominal or late run whose scheduling differs from the intended scenario,
record the actual verdict. Five pairs are a short acceptance exercise,
not a statistical real-time guarantee.

For negative controls, copy an original trace into a separate directory
and remove a correlation field or change one clock domain. Label the
copies as modified offline controls. Preserve the originals. Require
Indeterminate and no inferred first-delay node or stale overlay.

A completed capture has status collected_not_analyzed, not PASS. Only
the existing analyzer and the reviewed results can establish acceptance.
The host tests use mock SSH data and cannot establish native execution.
