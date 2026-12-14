# QNX synchronous IPC latency workload

This two-process test exercises real **QNX** channel-based synchronous message passing, not TCP or MQTT.

- `server` creates a named QNX channel under `/dev/name/local/deadline-inspector-ipc`.
- `client` uses `name_open()` and periodic `MsgSend()` requests.
- The server deliberately performs a bounded amount of busy work, then `MsgReply()` unblocks the client.
- The client writes the same eight-column deadline CSV format supported by Deadline Inspector. A fifth optional argument writes a **separate ClockCycles() bracket CSV**, with one pair of hardware cycle-counter readings around each synchronous MsgSend call.

The experiment isolates a known server-side delay and can show a before/after deadline-miss comparison. It is **not** a formal real-time test, and cannot by itself demonstrate that the kernel or priority inheritance caused the observed latency.

## Build for QNX SDP 8 x86-64

With the QNX SDK environment already activated:

```sh
qcc -Vgcc_ntox86_64 -std=c11 -O2 -Wall -Wextra \
  qnx/ipc-fixture/ipc_fixture.c -o ipc-fixture
```

## Execute on QNX

In a QNX shell, run the server in the background:

```sh
./ipc-fixture server &
```

Capture a nominal run where server work lasts about 500 microseconds per request:

```sh
./ipc-fixture client 100 500 ipc-baseline.anchors.csv > ipc-baseline.csv
```

Then capture a degraded run where server work intentionally lasts about 3500 microseconds, exceeding the 2 ms client deadline:

```sh
./ipc-fixture client 100 3500 ipc-degraded.anchors.csv > ipc-degraded.csv
./ipc-fixture stop
```

After copying the CSV files to a Linux host, compare them with:

```sh
cargo run -p di-cli -- deadlines ipc-baseline.csv
cargo run -p di-cli -- deadlines ipc-degraded.csv
cargo run -p di-cli -- cycle-match ipc-baseline.csv ipc-baseline.trace.txt SERVER_PID ipc-baseline.match.json ipc-baseline.anchors.csv
cargo run -p di-cli -- cycle-match ipc-degraded.csv ipc-degraded.trace.txt SERVER_PID ipc-degraded.match.json ipc-degraded.anchors.csv
```

The resulting CSV records the client's wake-up lag, synchronous call duration and signed deadline lateness. The 10 ms period and 2 ms relative deadline are fixed for this initial reference workload.

The original two-process IPC workload has been exercised successfully on a QNX 8 VM (19 November 2026), including 0/100 misses in the normal scenario versus 100/100 in the degraded scenario. The **ClockCycles sidecar has now been compiled and validated on QNX 8**, with 100 instrumented cycles in each of two new experiments on 19 November 2026. The above `cycle-match` commands require decoded traces acquired during each respective run, with the server PID independently identified in that run. `name_attach()` may require `PROCMGR_AID_PUBLIC_CHANNEL` on other QNX security configurations.

References:
- https://qnx.com/developers/docs/8.0/com.qnx.doc.neutrino.lib_ref/topic/n/name_attach.html
- https://qnx.com/developers/docs/8.0/com.qnx.doc.neutrino.getting_started/topic/s1_msg_Server_framework.html
