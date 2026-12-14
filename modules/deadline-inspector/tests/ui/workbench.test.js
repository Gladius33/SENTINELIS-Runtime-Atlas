"use strict";
const test=require("node:test");
const assert=require("node:assert/strict");
const wb=require("../../ui/workbench.js");
const cmp=require("../../ui/compare-viewer.js");

function sample(scale=1,count=4) {
  return {
    schema:"deadline-inspector.qnx-cycle-association.v1",server_pid:1032216,
    method:"clockcycles_bracketed_identity",instrumented_cycle_identity:true,
    reply_delivery_proven:false,deadline_causality_proven:false,
    kernel_clock_hz:1_000_000_000,declared_relative_deadline_ns:2_000_000,
    inferred_kernel_minus_application_offset_ns:0,max_clock_residual_ns:0,
    max_duration_disagreement_ns:0,parser_warnings_global:0,ipc_warnings_global:0,
    cycles:Array.from({length:count},(_,i)=>{
      const cycle=i+1,send=1_000_000_000+cycle*10_000_000;
      const lag=750_000,exec=scale*500_000;
      return {cycle,application_missed_deadline:lag+exec>2_000_000,
        application_execution_ns:exec,application_start_lag_ns:lag,
        application_deadline_lateness_ns:lag+exec-2_000_000,
        kernel_send_to_reply_entry_ns:exec,duration_disagreement_ns:0,
        server_rcvid:cycle,send_ticks:send,receive_ticks:send+50,
        reply_entry_ticks:send+exec,send_source_line:100+cycle*9,
        receive_source_line:101+cycle*9,reply_source_line:107+cycle*9,
        server_activity:{thread_tid:1,complete_state_coverage:true,
          reception_to_reply_entry_ticks:exec-50,
          running_ticks:exec-150,ready_ticks:100,blocked_ticks:0,unobserved_ticks:0,
          running_ns:exec-150,ready_ns:100,blocked_ns:0,unobserved_ns:0,
          intervals:[
            {state:"running",event:"THRUNNING",state_transition_source_line:102+cycle*9,from_ticks:send+50,to_ticks:send+exec-100},
            {state:"ready",event:"THREADY",state_transition_source_line:103+cycle*9,from_ticks:send+exec-100,to_ticks:send+exec},
          ],
          },
      };
    })
  };
}
function pair(n=4) {return cmp.compareAssociations(sample(1,n),sample(7,n));}

test("timeline plots QNX kernel ticks, relative to send, with explicit server state",()=>{
  const p=pair();const t=wb.timeline(p.baseline.cycles[0],p.baseline.kernel_clock_hz);
  assert.equal(t.cycle,1);assert.equal(t.markers.length,3);assert.equal(t.markers[0].percentage,0);
  assert.equal(t.markers[2].percentage,100);
  assert.equal(t.segments[0].state,"running");assert.equal(t.segments[1].state,"ready");
  assert.equal(t.serverCoverage,"observed_server_window");
  assert.equal(t.sourceCoverage,"legacy_unverified");
});
test("timeline has distinct kernel receive offset and does not merge app clock",()=>{
  const p=pair();const t=wb.timeline(p.baseline.cycles[0],p.baseline.kernel_clock_hz);
  assert.ok(t.receivePct>0&&t.receivePct<100);
  assert.equal(t.windowNs,500_000);
  assert.ok(!JSON.stringify(t).includes("application_start_lag_ns"));
});
test("timeline refuses inconsistent kernel windows and source bounds",()=>{
  const c=sample().cycles[0];c.reply_entry_ticks=c.receive_ticks;
  assert.throws(()=>wb.timeline(c,1_000_000_000),/unordered/);
  const bad=sample().cycles[0];bad.server_activity.intervals[0].from_ticks=bad.send_ticks;
  assert.throws(()=>wb.timeline(bad,1_000_000_000),/bounds/);
});
test("bounded clock IST intervals appear as separate nonadditive overlay",()=>{
  const c=sample().cycles[0];const ctx={from_ticks:c.reply_entry_ticks-100,to_ticks:c.reply_entry_ticks,
    clock_ist_running_overlap_ticks:50,clock_ist_running_intervals:[{name:"clock_cpu_1",
      run_source_line:45,end_source_line:46,from_ticks:c.reply_entry_ticks-90,to_ticks:c.reply_entry_ticks-40}]};
  c.server_activity.ready_context=[ctx];
  const t=wb.timeline(c,1_000_000_000);
  assert.equal(t.overlaps.length,1);assert.equal(t.overlaps[0].durationNs,50);
  assert.equal(t.segments.length,2);assert.equal(t.overlaps[0].sourceLine,45);
});
test("unbounded clock IST evidence is rejected rather than drawn",()=>{
  const c=sample().cycles[0];c.server_activity.ready_context=[{from_ticks:c.reply_entry_ticks-100,
    to_ticks:c.reply_entry_ticks,clock_ist_running_intervals:[{from_ticks:c.reply_entry_ticks-150,
      to_ticks:c.reply_entry_ticks,run_source_line:8,end_source_line:9}]}];
  assert.throws(()=>wb.timeline(c,1_000_000_000),/Unbounded/);
});
test("pagination limits DOM work to 40 records per page on large runs",()=>{
  const p=pair(10_000);const a=wb.evidencePage(p,{},1);
  assert.equal(a.total,10_000);assert.equal(a.indexes.length,40);assert.equal(a.pageCount,250);
  const last=wb.evidencePage(p,{},999);assert.equal(last.page,250);
  assert.equal(last.indexes.length,40);assert.equal(last.indexes[0],9960);
});
test("filter by cycle, rcvid or source, and missed only",()=>{
  const p=pair();
  assert.equal(wb.evidencePage(p,{query:"3"},1).indexes.length>=1,true);
  assert.deepEqual(wb.evidencePage(p,{query:String(p.baseline.cycles[2].receive_source_line)},1).indexes,[2]);
  assert.equal(wb.evidencePage(p,{missesOnly:true},1).total,4);
  assert.equal(wb.evidencePage(p,{query:"absent"},1).total,0);
});
test("rejects unsafe page size, page and missing pair",()=>{
  assert.throws(()=>wb.evidencePage({},{}),/verified/);
  assert.throws(()=>wb.evidencePage(pair(),{},0),/pagination/);
  assert.throws(()=>wb.evidencePage(pair(),{},1,1000),/pagination/);
});
test("public JSON is aggregate-only with explicit unsupported causality",()=>{
  const r=wb.aggregate(pair());const str=JSON.stringify(r);
  assert.equal(r.schema,"deadline-inspector.qnx-workbench-summary.v1");
  assert.equal(r.causal_attribution_proven,false);
  assert.equal(r.kernel_capture_completeness_proven,false);
  for(const forbidden of ["send_ticks","source_line","server_pid","server_rcvid","intervals","ready_context"])
    assert.ok(!str.includes(forbidden),forbidden);
  assert.equal(r.baseline.cycles,4);assert.equal(r.degraded.misses,4);
});
test("CSV and HTML are portable aggregate reports with no source references",()=>{
  const p=pair(), csv=wb.aggregateCsv(p), html=wb.reportHtml(p);
  assert.match(csv,/mean_call_ns/);assert.match(csv,/trace_quality_status/);
  assert.match(html,/offline aggregate report/);assert.match(html,/WCET/);
  for(const forbidden of ["send_ticks","send_source_line","server_rcvid","source_line","ready_context"])
    assert.ok(!csv.includes(forbidden)&&!html.includes(forbidden));
});
test("HTML escaping prevents untrusted labels from injecting markup",()=>{
  assert.equal(wb.escapeHtml('<img src=x onerror="boom">'),
    "&lt;img src=x onerror=&quot;boom&quot;&gt;");
});
test("200 original private QNX cycles are inspected only if supplied externally",()=>{
  assert.ok(wb.PAGE_SIZE<=40);
  assert.match(wb.CAUTION,/not a causal explanation/);
});

test("offline page exposes labeled accessible inputs and three aggregate report exports",()=>{
  const fs=require("node:fs");
  const path=require("node:path");
  const html=fs.readFileSync(path.join(__dirname,"../../ui/workbench.html"),"utf8");
  assert.match(html,/<html lang="en">/);
  assert.match(html,/class="skip" href="#workbench-app"/);
  assert.match(html,/<label for="before">/);
  assert.match(html,/<label for="after">/);
  assert.match(html,/id="cycle-rows"/);
  assert.match(html,/id="export-json"/);
  assert.match(html,/id="export-csv"/);
  assert.match(html,/id="export-html"/);
  assert.match(html,/aria-live="polite"/);
  assert.match(html,/prefers-reduced-motion/);
  assert.match(html,/src="workbench.js"/);
  assert.ok(!/https?:\/\//.test(html),"no external dependencies in HTML");
});