# Controlled QNX 8 IPC excerpts (observed on 19 November 2026)

These two files contain selected **unaltered event records** from two real
QNX 8 \`traceprinter\` outputs recorded under QEMU/KVM. They are not full
captures and cannot support a claim that the capture was lossless or that
all 100 real exchanges were checked by the abbreviated fixtures.

The QNX kernel frequency and CPU count were copied from the original trace
headers. No proprietary \`.kev\` data or complete decoded trace is published.

The exact original source lines (0-based entries not used) for the four groups
of \`SND_MESSAGE\`, \`THRUNNING\`, \`REC_MESSAGE\` and \`MSG_REPLYV\` in each
recording are:

- Baseline:
  1. 44066, 44068, 44069, 44076
  2. 44664, 44666, 44667, 44690
  3. 44843, 44846, 44849, 44869
  4. 45528, 45530, 45531, 45548
- Degraded:
  1. 13863, 13865, 13866, 13889
  2. 13947, 13950, 13980, 13981
  3. 14039, 14042, 14072, 14073
  4. 14131, 14134, 14164, 14165

**Important:** line numbers reported by the CLI when reading these excerpts
refer to the *excerpt files*, not to the original 233,688-line and 57,259-line
captures. The mapping above permits inspection of original evidence without
committing entire private traces.

Each \`MSG_REPLYV\` event indicates syscall entry, not successful response
delivery. No per-cycle association with an application CSV is asserted.
