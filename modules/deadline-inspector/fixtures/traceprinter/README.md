# Traceprinter regression fixtures

- `thread-states.synthetic.txt`: synthetic scheduling-state records.
- `ipc-reference.synthetic.txt`: synthetic IPC sequence.
- `qnx8-20261119-reduced.txt`: **real QNX 8 trace-derived event excerpt**, recorded November 19, 2026, reduced to selected lines. It exercises duplicate `rcvid` values across two receiving server PIDs and `MSG_ERROR` completion.
- `qnx8-20261119-readme.md`: provenance and limitations of that excerpt.

The real binary `.kev` and full decoded user trace are not part of this repository. Regression fixtures must not be treated as evidence for untested QNX configurations or inferred application deadlines.
