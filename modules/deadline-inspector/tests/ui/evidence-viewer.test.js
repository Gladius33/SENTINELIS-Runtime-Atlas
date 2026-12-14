"use strict";
const test = require("node:test");
const assert = require("node:assert/strict");
const { validateEvidence, toMs, formatDuration, rowsFor } = require("../../ui/evidence-viewer.js");

function sample() {
  return {
    schema: "deadline-inspector.qnx-ipc-evidence.v1",
    server_pid: 1789976,
    kernel_cycles_per_second: 1_497_738_392,
    application_clock_aligned: false,
    successful_reply_delivery_confirmed: false,
    quality: {
      parser_warnings: 0, ipc_warnings_global: 0,
      ambiguous_chains_global: 0, missing_control_buffers: 0,
      observed_evidence_incomplete: false
    },
    outcomes: {
      verified_reply_calls: 1, unverified_reply_calls: 0,
      error_calls: 0, pending_chains: 0
    },
    latency: {
      send_to_receive: null, receive_to_reply_call: null, send_to_reply_call: null
    },
    reply_calls: [{
      rcvid: 1, send_ticks: 100, receive_ticks: 125, reply_call_ticks: 225,
      send_to_receive_ticks: 25, receive_to_reply_call_ticks: 100,
      send_to_reply_call_ticks: 125,
      send_source_line: 5, receive_source_line: 7, reply_call_source_line: 8,
      caller_pid_observed: true, outcome: "reply_syscall_entry_only"
    }],
    error_calls: [], pending: []
  };
}

test("accepts numeric evidence and preserves source references", () => {
  const data = validateEvidence(sample());
  assert.equal(data.server_pid, 1789976);
  assert.equal(rowsFor(data)[0].lines.join(","), "5,7,8");
  assert.equal(rowsFor(data)[0].totalTicks, 125);
});
test("rejects a contradictory duration", () => {
  const data = sample();
  data.reply_calls[0].send_to_receive_ticks = 30;
  assert.throws(() => validateEvidence(data), /Contradictory/);
});
test("rejects an unsupported clock-alignment claim", () => {
  const data = sample();
  data.application_clock_aligned = true;
  assert.throws(() => validateEvidence(data), /alignment or reply-delivery claim/);
});
test("rejects inconsistent outcome counts", () => {
  const data = sample();
  data.outcomes.verified_reply_calls = 2;
  assert.throws(() => validateEvidence(data), /Inconsistent/);
});
test("ticks convert only with positive known kernel frequency", () => {
  assert.equal(toMs(1_000_000, 1_000_000_000), 1);
  assert.equal(toMs(100, null), null);
  assert.equal(formatDuration(42, null), "42 ticks");
});
test("rejects unsafe integers that lose precision in JavaScript", () => {
  const data = sample();
  data.reply_calls[0].reply_call_ticks = Number.MAX_SAFE_INTEGER + 1;
  assert.throws(() => validateEvidence(data), /Invalid/);
});
