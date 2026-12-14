# Native QNX deadline probe

The C reference fixture uses QNX-compatible POSIX monotonic timestamps and absolute sleeps.
It runs 100 cycles, nominally 10 ms apart, with a relative 2 ms deadline and
approximately 0.5 ms of synthetic busy work. It emits a CSV to stdout.

Build from a shell with QNX SDP 8 sourced:

```sh
mkdir -p build
qcc -Vgcc_ntox86_64 -std=c11 -O2 qnx/deadline-probe/deadline_probe.c -o build/deadline-probe
```

Run it inside an x86-64 QNX 8 guest. See the root README for an SSH example.

This fixture is not a real-world industrial workload and does not establish a WCET guarantee.
