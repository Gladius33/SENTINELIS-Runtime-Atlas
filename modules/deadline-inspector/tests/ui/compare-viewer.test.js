"use strict";
const test = require("node:test");
const assert = require("node:assert/strict");
const {compareAssociations,publicSummary,formatNs} = require("../../ui/compare-viewer.js");
function run(work=500000) {
  const lag = 800000;
  return {
    schema:"deadline-inspector.qnx-cycle-association.v1",
    server_pid:1032216, kernel_clock_hz:1497656610,
    declared_relative_deadline_ns:2000000,
    method:"clockcycles_bracketed_identity", instrumented_cycle_identity:true,
    reply_delivery_proven:false,deadline_causality_proven:false,
    max_clock_residual_ns:0,max_duration_disagreement_ns:20000,
    parser_warnings_global:0,ipc_warnings_global:0,
    cycles:[1,2,3,4].map(i=>({cycle:i,
      application_execution_ns:work, application_start_lag_ns:lag,
      application_deadline_lateness_ns:lag+work-2000000,
      application_missed_deadline:lag+work>2000000,
      kernel_send_to_reply_entry_ns:work-20000,duration_disagreement_ns:-20000,
      server_rcvid:1,send_ticks:10000000*i,receive_ticks:10000000*i+100,
      reply_entry_ticks:10000000*i+200,send_source_line:i*10,
      receive_source_line:i*10+1,reply_source_line:i*10+2,
    }))
  };
}
test("compares anchored valid QNX runs, and does not claim cause",()=>{
  const c=compareAssociations(run(),run(3500000));
  assert.equal(c.before.cycles,4);
  assert.equal(c.before.misses,0);
  assert.equal(c.after.misses,4);
  assert.equal(c.delta.meanCallNs,3000000);
  assert.equal(c.delta.missedPercentagePoints,100);
  assert.equal(c.deadline_causality_proven,false);
  assert.equal(c.reply_delivery_proven,false);
  assert.equal(c.before.meanReadyNs,null);
  assert.equal(formatNs(null),"Not measured");
});
test("export contains only descriptive aggregates and no source lines",()=>{
  const c=compareAssociations(run(),run(3500000));
  const result=publicSummary(c);
  assert.equal(result.evidence_kind,"descriptive_comparison_only");
  assert.equal(result.after.misses,4);
  assert.equal(JSON.stringify(result).includes("send_source_line"),false);
  assert.equal(JSON.stringify(result).includes("cycles\""),true);
  assert.ok(!Object.hasOwn(result,"baseline"));
});
test("refuses unanchored evidence",()=>{
  const baseline=run();baseline.instrumented_cycle_identity=false;
  baseline.method="unverified_sequence_candidate";
  assert.throws(()=>compareAssociations(baseline,run(3500000)),/ClockCycles-bracketed/);
});
test("refuses incompatible deadline or sample size or cycle labels",()=>{
  const a=run(),b=run(3500000);
  b.declared_relative_deadline_ns=3000000;
  b.cycles.forEach(c=>{c.application_deadline_lateness_ns-=1000000;c.application_missed_deadline=c.application_deadline_lateness_ns>0;});
  assert.throws(()=>compareAssociations(a,b),/Different application deadlines/);
  const truncated=run(3500000);truncated.cycles.pop();
  assert.throws(()=>compareAssociations(a,truncated),/at least four/);
  const mismatch=run(3500000);mismatch.cycles=mismatch.cycles.map(c=>({
    ...c,cycle:c.cycle+1
  }));
  assert.throws(()=>compareAssociations(a,mismatch),/Different cycle numbering/);
});
test("refuses forged application deadline measurements",()=>{
  const bogus=run();bogus.cycles[0].application_missed_deadline=true;
  assert.throws(()=>compareAssociations(bogus,run(3500000)),/inconsistent/);
});
test("reports scheduler-state metrics as unknown without coverage",()=>{
  const c=compareAssociations(run(),run(3500000));
  assert.equal(c.before.hasCompleteServerStates,false);
  assert.equal(c.after.meanClockIstOverlapNs,null);
  assert.equal(c.after.missesAfterSubtractingReady,null);
});

test("legacy exports retain unknown capture-quality state, never certified clean",()=>{
  const c=compareAssociations(run(),run(3500000));
  assert.equal(c.before.traceQualityStatus,"unverified_legacy_export");
  assert.equal(c.after.bufferContinuityObserved,null);
});
test("propagates source-linked unavailable scheduler confidence into comparison",()=>{
  const a=run(),b=run(3500000);
  a.cycles[0].scheduler_state_confidence={
    status:"unavailable", unavailable_reason:"no observed running thread for reply syscall",
    unobserved_ticks:null,causal_explanation_proven:false
  };
  const c=compareAssociations(a,b);
  assert.equal(c.baseline.cycles[0].scheduler_state_confidence.status,"unavailable");
  const fake=structuredClone(a);
  fake.cycles[0].scheduler_state_confidence.status="observed_full_window";
  assert.throws(()=>compareAssociations(fake,b),/Scheduler-state confidence/);
});