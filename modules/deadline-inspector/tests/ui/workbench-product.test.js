"use strict";
const test=require("node:test"),assert=require("node:assert/strict");
const fs=require("node:fs"),path=require("node:path");
const cmp=require("../../ui/compare-viewer.js");
const wb=require("../../ui/workbench.js");
const root=path.resolve(__dirname,"../..");
const fixture=fs.readFileSync(path.join(root,"ui/workbench.html"),"utf8");

function sample(scale=1) {
 return {schema:"deadline-inspector.qnx-cycle-association.v1",server_pid:1032216,
 method:"clockcycles_bracketed_identity",instrumented_cycle_identity:true,
 reply_delivery_proven:false,deadline_causality_proven:false,
 kernel_clock_hz:1497656610,declared_relative_deadline_ns:2000000,
 inferred_kernel_minus_application_offset_ns:0,max_clock_residual_ns:0,
 max_duration_disagreement_ns:0,parser_warnings_global:0,ipc_warnings_global:0,
 cycles:[1,2,3,4].map((n)=>{const start=1000000+n*1200000;
  const ns=scale*500000;return {cycle:n,application_missed_deadline:scale>2,
   application_execution_ns:ns,application_start_lag_ns:750000,
   application_deadline_lateness_ns:ns+750000-2000000,
   kernel_send_to_reply_entry_ns:ns,duration_disagreement_ns:0,
   server_rcvid:1,send_ticks:start,receive_ticks:start+100,
   reply_entry_ticks:start+1000*n,send_source_line:5*n+2,
   receive_source_line:5*n+4,reply_source_line:5*n+5};})};
}
const pair=()=>cmp.compareAssociations(sample(),sample(5));

test("exact cycle selector isolates cycle 2 even when source lines also contain 2",()=>{
 const p=pair();
 assert.deepEqual(wb.evidencePage(p,{query:"cycle:2"}).indexes,[1]);
 assert.deepEqual(wb.evidencePage(p,{query:"#2"}).indexes,[1]);
 assert.ok(wb.evidencePage(p,{query:"2"}).total>=2);
});
test("source: and rcvid: selectors target exact inspected identifiers",()=>{
 const p=pair();
 const c=p.baseline.cycles[3];
 assert.deepEqual(wb.evidencePage(p,{query:"line:"+c.reply_source_line}).indexes,[3]);
 assert.equal(wb.evidencePage(p,{query:"rcvid:1"}).total,4);
 assert.equal(wb.evidencePage(p,{query:"cycle:100"}).total,0);
});
test("primary product navigation targets real offline standalone view files",()=>{
 for (const target of ["compare-viewer.html","cycle-viewer.html","index.html"]){
  assert.match(fixture,new RegExp('href="'+target+'"'));
  assert.ok(fs.existsSync(path.join(root,"ui",target)),target+" is missing");
 }
 assert.match(fixture,/aria-label="Product sections"/);
 assert.match(fixture,/id="load-sample"/);
 assert.match(fixture,/id="before-state"/);
 assert.match(fixture,/id="after-state"/);
 assert.match(fixture,/id="kpi-degraded"/);
});
test("public QNX samples are embedded in source and loaded before each viewer",()=>{
 for (const file of ["workbench.html","compare-viewer.html","cycle-viewer.html","index.html"]){
  const s=fs.readFileSync(path.join(root,"ui",file),"utf8");
  assert.match(s,/demo-samples\.js/);
  const sample=s.indexOf('src="demo-samples.js"')>=0?s.indexOf('src="demo-samples.js"'):s.indexOf('src=".\/demo-samples.js"');
  const last=file==="workbench.html"?s.lastIndexOf('src="workbench.js"'):file==="index.html"?s.lastIndexOf('src="./evidence-viewer.js"'):file==="compare-viewer.html"?s.lastIndexOf('src="compare-viewer.js"'):s.lastIndexOf('src="./cycle-viewer.js"');
  assert.ok(sample>=0&&last>sample,file+" demo script loaded out of order");
 }
 const starter=fs.readFileSync(path.join(root,"ui/demo-samples.js"),"utf8");
 assert.match(starter,/DeadlineDemoSamples\s*=\s*\{/);
 assert.match(starter,/"schema":"deadline-inspector.qnx-cycle-association.v1"/);
 assert.ok(starter.length > 1000,"Four genuine QNX cycle excerpts must be present");
});
test("product interface retains rigorous evidence boundaries and privacy",()=>{
 assert.match(fixture,/Kernel-tick domain/);
 assert.match(fixture,/no raw QNX traces/i);
 assert.match(fixture,/aria-live="polite"/);
 const p=pair();const v=JSON.stringify(wb.aggregate(p));
 for(const key of ["server_rcvid","send_ticks","source_line","ready_context"])
  assert.ok(!v.includes(key),key);
});