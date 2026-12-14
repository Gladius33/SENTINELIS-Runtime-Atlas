# QNX ClockCycles 2026-11-19 — real evidence regression excerpts

These files contain the **first four measured cycles of each real QNX 8
ClockCycles-instrumented campaign**, captured November 19, 2026 in QEMU/KVM.

- QNX SDP 8.0.0, x86-64, two vCPUs.
- Receiving server PID in this session: `1032216`.
- Trace clock frequency: `1,497,656,610 cycles/s` (both original headers).
- `.real.csv` and `.real.anchors.csv` preserve all eight original
  application fields and all original ClockCycles values, respectively.
- `.real-excerpt.txt` preserves the original **event header lines, timestamps,
  CPU IDs, PID, thread state and rcvid** for the selected events. Other QNX
  processes, unrelated event lines and message payloads are intentionally
  removed, and only the `rcvid` subfield is retained from MSG_REPLYV entries.
- Because these are **noncontiguous extracts**, source-line numbers in a
  Rust report reading the excerpts are excerpt-file line numbers, **not
  original trace line numbers**. The original lines are documented below.

| Run | Cycle | SND_MESSAGE line | REC_MESSAGE line | Reply caller THRUNNING line | MSG_REPLYV line |
| --- | ---: | ---: | ---: | ---: | ---: |
| Baseline | 1 | 27897 | 27900 | 27899 | 27907 |
| Baseline | 2 | 27965 | 27968 | 27967 | 27991 |
| Baseline | 3 | 28049 | 28052 | 28051 | 28075 |
| Baseline | 4 | 28136 | 28142 | 28141 | 28159 |
| Degraded | 1 | 14099 | 14102 | 14132 | 14133 |
| Degraded | 2 | 14197 | 14200 | 14199 | 14217 |
| Degraded | 3 | 14275 | 14280 | 14300 | 14303 |
| Degraded | 4 | 14361 | 14364 | 14394 | 14395 |

The original binary `.kev` files and both full decoded traces **remain
outside the GitHub repository**. These four-cycle CI fixtures validate the
pipeline's actual recorded clock brackets; they are not a substitute for
the full 100-cycle validation performed separately on the user-provided
archive.

The matching method is *clockcycles_bracketed_identity*. The timestamps
bracket kernel send/receive/reply syscall **entry**. The data do not prove
successful reply delivery, each deadline miss's root cause, or a formal
worst-case execution-time bound.
