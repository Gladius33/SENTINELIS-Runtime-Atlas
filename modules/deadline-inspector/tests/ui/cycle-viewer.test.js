"use strict";
const test = require("node:test");
const assert = require("node:assert/strict");
const { validateAssociation, filterCycles, stats, duration } = require("../../ui/cycle-viewer.js");

function sample() {
  return {
    schema: "deadline-inspector.qnx-cycle-association.v1",
    server_pid: 1789976,
    method: "unverified_sequence_candidate",
    instrumented_cycle_identity: false,
    reply_delivery_proven: false,
    deadline_causality_proven: false,
    kernel_clock_hz: 1497738392,
    declared_relative_deadline_ns: 2000000,
    inferred_kernel_minus_application_offset_ns: 429420292,
    max_clock_residual_ns: 40648,
    max_duration_disagreement_ns: 101449,
    parser_warnings_global: 0,
    ipc_warnings_global: 0,
    cycles: [1, 2, 3, 4].map((cycle) => {
      const lag = 800000, exec = cycle === 3 ? 3500000 : 500000;
      return {
        cycle,
        application_missed_deadline: cycle === 3,
        application_execution_ns: exec,
        application_start_lag_ns: lag,
        application_deadline_lateness_ns: lag + exec - 2000000,
        kernel_send_to_reply_entry_ns: exec - 20000,
        duration_disagreement_ns: -20000,
        server_rcvid: 1,
        send_ticks: 3000000000000 + cycle * 100000000,
        receive_ticks: 3000000000100 + cycle * 100000000,
        reply_entry_ticks: 3000000000200 + cycle * 100000000,
        send_source_line: cycle * 4,
        receive_source_line: cycle * 4 + 1,
        reply_source_line: cycle * 4 + 2
      };
    })
  };
}
test("validates candidate evidence and counts misses", () => {
  const data = validateAssociation(sample());
  assert.equal(stats(data).misses, 1);
  assert.equal(filterCycles(data.cycles, "3", true).length, 1);
  assert.equal(duration(1500000), "1.500 ms");
});
test("accepts explicitly bracketed method but not root-cause claims", () => {
  const data = sample();
  data.method = "clockcycles_bracketed_identity";
  data.instrumented_cycle_identity = true;
  assert.equal(validateAssociation(data).instrumented_cycle_identity, true);
  data.deadline_causality_proven = true;
  assert.throws(() => validateAssociation(data), /confidence claim/);
});
test("rejects fabricated deadline flag or lateness", () => {
  const data = sample();
  data.cycles[0].application_missed_deadline = true;
  assert.throws(() => validateAssociation(data), /inconsistent/);
});
test("rejects missing event timestamps and unordered cycles", () => {
  const data = sample();
  data.cycles[1].receive_ticks = data.cycles[1].send_ticks - 1;
  assert.throws(() => validateAssociation(data), /ordering/);
  const second = sample();
  second.cycles[2].cycle = 7;
  assert.throws(() => validateAssociation(second), /Noncontiguous/);
});
test("rejects unsafe cycle-counter integers", () => {
  const data = sample();
  data.cycles[0].send_ticks = Number.MAX_SAFE_INTEGER + 5;
  assert.throws(() => validateAssociation(data), /Invalid integer/);
});
test("filters by rcvid, cycle and original trace line", () => {
  const data = validateAssociation(sample());
  assert.equal(filterCycles(data.cycles, "0x1", false).length, 4);
  assert.equal(filterCycles(data.cycles, "14", false).length, 1);
  assert.equal(filterCycles(data.cycles, "", true).length, 1);
});

// Realistic server-state accounting, including READY time and source lines.
test("accepts bounded server thread slices and rejects forged scheduler accounting", () => {
  const data = sample();
  const row = data.cycles[0];
  row.server_activity = {
    thread_tid: 1,
    complete_state_coverage: true,
    reception_to_reply_entry_ticks: 100,
    running_ticks: 80,
    ready_ticks: 20,
    blocked_ticks: 0,
    unobserved_ticks: 0,
    running_ns: 54,
    ready_ns: 13,
    blocked_ns: 0,
    unobserved_ns: 0,
    observation: "server_running_dominates_observed_processing_window",
    intervals: [
      {state:"running", event:"THRUNNING", state_transition_source_line:11,
       from_ticks:row.receive_ticks, to_ticks:row.receive_ticks+20},
      {state:"ready", event:"THREADY", state_transition_source_line:12,
       from_ticks:row.receive_ticks+20, to_ticks:row.receive_ticks+40},
      {state:"running", event:"THRUNNING", state_transition_source_line:13,
       from_ticks:row.receive_ticks+40, to_ticks:row.reply_entry_ticks}
    ]
  };
  assert.equal(validateAssociation(data).cycles[0].server_activity.ready_ticks, 20);
  const corrupted = structuredClone(data);
  corrupted.cycles[0].server_activity.running_ticks = 100;
  assert.throws(() => validateAssociation(corrupted), /Server state durations/);
  const missing = structuredClone(data);
  missing.cycles[0].server_activity.intervals[1].from_ticks++;
  assert.throws(() => validateAssociation(missing), /State intervals overlap/);
});


test("accepts source-linked READY context and refuses fabricated causal claims", () => {
  const data = sample();
  const row = data.cycles[0];
  const start = row.receive_ticks;
  row.server_activity = {
    thread_tid: 1, complete_state_coverage: true,
    reception_to_reply_entry_ticks: 100,
    running_ticks: 80, ready_ticks: 20, blocked_ticks: 0, unobserved_ticks: 0,
    running_ns: 54, ready_ns: 13, blocked_ns: 0, unobserved_ns: 0,
    observation: "server_running_dominates_observed_processing_window",
    intervals: [
      {state: "running", event: "THRUNNING", state_transition_source_line: 11,
       from_ticks: start, to_ticks: start + 20},
      {state: "ready", event: "THREADY", state_transition_source_line: 12,
       from_ticks: start + 20, to_ticks: start + 40},
      {state: "running", event: "THRUNNING", state_transition_source_line: 13,
       from_ticks: start + 40, to_ticks: row.reply_entry_ticks}
    ],
    ready_context: [{
      from_ticks: start + 20, to_ticks: start + 40,
      state_transition_source_line: 12, candidate_cpu: 1,
      classification: "peer_and_interrupt_events_observed",
      peer_running_event_count: 1, interrupt_event_count: 1,
      preceding_interrupt_event_count: 1, preceding_interrupt_lookback_ticks: 14977,
      preceding_interrupt_events: [{
        source_line: 16, clock_ticks: start + 19, class: "INTERRUPT",
        name: "INT_DELIVER", pid: null, tid: null, priority: null
      }],
      truncated: false, causality_proven: false,
      peer_running_events: [{
        source_line: 14, clock_ticks: start + 22, class: "THREAD",
        name: "THRUNNING", pid: 52, tid: 2, priority: 12
      }],
      interrupt_events: [{
        source_line: 15, clock_ticks: start + 24, class: "INT_ENTR",
        name: "0x20", pid: null, tid: null, priority: null
      }]
    }]
  };
  assert.equal(validateAssociation(data).cycles[0].server_activity.ready_context.length, 1);
  const falseCause = structuredClone(data);
  falseCause.cycles[0].server_activity.ready_context[0].causality_proven = true;
  assert.throws(() => validateAssociation(falseCause), /causal claim/);
  const falseTiming = structuredClone(data);
  falseTiming.cycles[0].server_activity.ready_context[0].peer_running_events[0].clock_ticks = start + 50;
  assert.throws(() => validateAssociation(falseTiming), /context source event/);
  const falseClassification = structuredClone(data);
  falseClassification.cycles[0].server_activity.ready_context[0].classification = "priority_inversion";
  assert.throws(() => validateAssociation(falseClassification), /classification/);
  const missingReady = structuredClone(data);
  missingReady.cycles[0].server_activity.ready_context = [];
  assert.throws(() => validateAssociation(missingReady), /correspond/);
});

test("rejects fabricated QNX8 pre-READY interrupt timing", () => {
  const data = sample();
  const row = data.cycles[0], start = row.receive_ticks;
  row.server_activity = {
    thread_tid: 1, complete_state_coverage: true,
    reception_to_reply_entry_ticks: 100,
    running_ticks: 80, ready_ticks: 20, blocked_ticks: 0, unobserved_ticks: 0,
    running_ns: 54, ready_ns: 13, blocked_ns: 0, unobserved_ns: 0,
    observation: "server_running_dominates_observed_processing_window",
    intervals: [
      {state:"running", event:"THRUNNING", state_transition_source_line:11,
       from_ticks:start, to_ticks:start+20},
      {state:"ready", event:"THREADY", state_transition_source_line:12,
       from_ticks:start+20, to_ticks:start+40},
      {state:"running", event:"THRUNNING", state_transition_source_line:13,
       from_ticks:start+40, to_ticks:row.reply_entry_ticks}
    ],
    ready_context: [{
      from_ticks:start+20, to_ticks:start+40, state_transition_source_line:12,
      candidate_cpu:1, classification:"interrupt_event_observed",
      peer_running_event_count:0, interrupt_event_count:0,
      preceding_interrupt_event_count:1, preceding_interrupt_lookback_ticks:14977,
      peer_running_events:[], interrupt_events:[],
      preceding_interrupt_events:[{source_line:15, clock_ticks:start+18,
        class:"INTERRUPT", name:"INT_DELIVER", pid:null, tid:null, priority:null}],
      truncated:false, causality_proven:false
    }]
  };
  assert.equal(validateAssociation(data).cycles[0].server_activity.ready_context.length, 1);
  const incorrect = structuredClone(data);
  incorrect.cycles[0].server_activity.ready_context[0].preceding_interrupt_events[0].clock_ticks = start + 21;
  assert.throws(() => validateAssociation(incorrect), /context source event/);
  const invalidEvent = structuredClone(data);
  invalidEvent.cycles[0].server_activity.ready_context[0].preceding_interrupt_events[0].name = "UNSUPPORTED";
  assert.throws(() => validateAssociation(invalidEvent), /context source event/);
});


test("validates bounded clock IST source overlap and conservative deadline sensitivity", () => {
  const data = sample();
  data.method = "clockcycles_bracketed_identity";
  data.instrumented_cycle_identity = true;
  const c = data.cycles[0], start = c.receive_ticks;
  const clockTicks = 6;
  const clockNs = Math.floor(clockTicks * 1e9 / data.kernel_clock_hz);
  c.server_activity = {
    thread_tid: 1, complete_state_coverage: true,
    reception_to_reply_entry_ticks: 100,
    running_ticks: 80, ready_ticks: 20, blocked_ticks: 0, unobserved_ticks: 0,
    running_ns: 54, ready_ns: 13, blocked_ns: 0, unobserved_ns: 0,
    observation: "server_running_dominates_observed_processing_window",
    clock_ist_running_overlap_ticks: clockTicks,
    clock_ist_running_overlap_ns: clockNs,
    intervals: [
      {state:"running", event:"THRUNNING", state_transition_source_line:11,
       from_ticks:start, to_ticks:start+20},
      {state:"ready", event:"THREADY", state_transition_source_line:12,
       from_ticks:start+20, to_ticks:start+40},
      {state:"running", event:"THRUNNING", state_transition_source_line:13,
       from_ticks:start+40, to_ticks:c.reply_entry_ticks}
    ],
    ready_context: [{
      from_ticks:start+20, to_ticks:start+40, state_transition_source_line:12,
      candidate_cpu:1, classification:"peer_running_event_observed",
      peer_running_event_count:1, interrupt_event_count:0,
      preceding_interrupt_event_count:0, preceding_interrupt_lookback_ticks:14977,
      peer_running_events:[{source_line:14, clock_ticks:start+22, class:"THREAD",
        name:"THRUNNING", pid:1, tid:6, priority:254}],
      interrupt_events:[], preceding_interrupt_events:[],
      clock_ist_running_overlap_ticks:clockTicks,
      clock_ist_interval_count:1,
      clock_ist_running_intervals:[{pid:1, tid:6, name:"clock_cpu_1",
        run_source_line:14, end_source_line:15,
        from_ticks:start+22, to_ticks:start+28}],
      truncated:false, causality_proven:false
    }]
  };
  c.deadline_sensitivity = {
    method:"arithmetic_subtraction_only",
    removed_observed_ready_ns:13,
    lateness_minus_ready_ns:c.application_deadline_lateness_ns - 13,
    still_missed_minus_ready:false,
    removed_clock_ist_overlap_ns:clockNs,
    lateness_minus_clock_ist_overlap_ns:c.application_deadline_lateness_ns - clockNs,
    still_missed_minus_clock_ist_overlap:false,
    causal_counterfactual_proven:false
  };
  assert.equal(validateAssociation(data).cycles[0].server_activity.clock_ist_running_overlap_ticks, 6);
  const forgedSource = structuredClone(data);
  forgedSource.cycles[0].server_activity.ready_context[0].clock_ist_running_intervals[0].end_source_line = 0;
  assert.throws(() => validateAssociation(forgedSource), /clock IST source interval/);
  const forgedDelay = structuredClone(data);
  forgedDelay.cycles[0].deadline_sensitivity.lateness_minus_ready_ns += 100;
  assert.throws(() => validateAssociation(forgedDelay), /sensitivity arithmetic/);
  const fakeCause = structuredClone(data);
  fakeCause.cycles[0].deadline_sensitivity.causal_counterfactual_proven = true;
  assert.throws(() => validateAssociation(fakeCause), /confidence/);
});

function qualityFixture() {
  return {
    schema: "deadline-inspector.qnx-trace-quality.v1",
    status: "limited",
    association_eligible: true,
    event_count: 80,
    kernel_clock_hz: 1497738392,
    declared_cpu_count: 2,
    control_buffer_records: 0,
    buffer_continuity_observed: false,
    missing_buffer_sequences: 0,
    parser_warning_count: 0,
    ipc_warning_count: 0,
    ipc_pending_chain_count: 0,
    ipc_ambiguous_chain_count: 0,
    source_issue_count: 0,
    source_issues: [],
    source_issues_truncated: false,
    limitations: [
      "Capture start/end not independently verified",
      "Reply delivery and causal attribution remain unproven",
      "No CONTROL:BUFFER records: buffer continuity unverified"
    ]
  };
}

test("trace quality reports lack of buffer continuity without inventing losses", () => {
  const data = sample();
  data.trace_quality = qualityFixture();
  assert.equal(validateAssociation(data).trace_quality.status, "limited");
  assert.equal(data.trace_quality.buffer_continuity_observed, false);
});

test("rejects forged no-defects confidence when no buffer control records exist", () => {
  const data = sample();
  data.trace_quality = qualityFixture();
  data.trace_quality.status = "observed_no_defects";
  assert.throws(() => validateAssociation(data), /continuity|overstated/);
});

test("rejects fabricated capture quality and source issues", () => {
  for (const mutation of [
    q => {q.association_eligible = false;},
    q => {q.missing_buffer_sequences = 1;},
    q => {q.source_issue_count = 1;},
    q => {q.source_issues.push({source_line:14, code:"fake", detail:"malformed"});},
    q => {q.kernel_clock_hz += 1;},
    q => {q.buffer_continuity_observed = true;},
    q => {q.parser_warning_count = 1;}
  ]) {
    const data = sample();
    data.trace_quality = qualityFixture();
    mutation(data.trace_quality);
    assert.throws(() => validateAssociation(data), /quality|confidence|contradict|continuity/i);
  }
});

test("supports source-linked global quality without claiming full capture completeness", () => {
  const data = sample();
  data.trace_quality = qualityFixture();
  data.trace_quality.status = "observed_no_defects";
  data.trace_quality.control_buffer_records = 3;
  data.trace_quality.buffer_continuity_observed = true;
  assert.equal(validateAssociation(data).trace_quality.status, "observed_no_defects");
  // A no-defects quality screen still says capture endpoints aren't proven.
  assert.ok(data.trace_quality.limitations.some(x => x.includes("start/end")));
});

test("records unavailable server scheduling confidence and refuses forged completion", () => {
  const data = sample();
  data.cycles[0].scheduler_state_confidence = {
    status:"unavailable", unavailable_reason:"no observed running thread for reply syscall",
    unobserved_ticks:null, causal_explanation_proven:false
  };
  assert.equal(validateAssociation(data).cycles[0].scheduler_state_confidence.status,"unavailable");
  const forged = structuredClone(data);
  forged.cycles[0].scheduler_state_confidence.status = "observed_full_window";
  assert.throws(() => validateAssociation(forged), /Scheduler-state confidence/);
  const fakeCause = structuredClone(data);
  fakeCause.cycles[0].scheduler_state_confidence.causal_explanation_proven = true;
  assert.throws(() => validateAssociation(fakeCause), /Scheduler-state confidence/);
});