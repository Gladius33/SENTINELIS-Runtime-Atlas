/* Deadline Inspector evidence workbench. Entirely offline; no external dependencies.
 * Kernel ticks are rendered against their OWN trace clock. Application
 * CLOCK_MONOTONIC and QNX kernel ticks must not be laid on one axis.
 */
(function (root, factory) {
  "use strict";
  const strict = typeof module === "object" && module.exports
    ? require("./cycle-viewer.js") : root.DeadlineCycleViewer;
  const comparison = typeof module === "object" && module.exports
    ? require("./compare-viewer.js") : root.DeadlineCompareViewer;
  const api = factory(strict, comparison);
  if (typeof module === "object" && module.exports) module.exports = api;
  if (typeof document !== "undefined" && document.getElementById("workbench-app")) api.init(document);
})(typeof globalThis !== "undefined" ? globalThis : this, function (strict, comparison) {
  "use strict";
  if (!strict || !comparison) throw new Error("The existing QNX validators must load first.");

  const STATES = Object.freeze(["running", "ready", "blocked", "unobserved"]);
  const PAGE_SIZE = 40;
  const MAX_FILE_BYTES = 32 * 1024 * 1024;
  const SCHEMA = "deadline-inspector.qnx-workbench-summary.v1";
  const CAUTION = "Observed state overlap is not a causal explanation. Kernel reply syscall entry is not proven delivery. QEMU/KVM timing is not a WCET guarantee.";

  function integer(n, label) {
    if (!Number.isSafeInteger(n) || n < 0) throw new Error("Invalid " + label);
    return n;
  }
  function percent(n, total) { return total ? 100 * n / total : 0; }
  function ns(ticks, frequency) {
    integer(ticks, "kernel tick duration");
    integer(frequency, "kernel frequency");
    if (!frequency) throw new Error("Missing kernel frequency");
    const exact=(BigInt(ticks) * 1_000_000_000n) / BigInt(frequency);
    if (exact > BigInt(Number.MAX_SAFE_INTEGER)) throw new Error("Kernel window too large for a safe nanosecond value");
    return Number(exact);
  }
  function millis(n) { return (n / 1e6).toFixed(3) + " ms"; }

  // This does not join the independent application clock with trace ticks.
  // It is intentionally a separate kernel-only axis, relative to send_ticks.
  function timeline(cycle, clockHz) {
    integer(clockHz, "clockHz");
    if (!clockHz) throw new Error("Invalid clockHz");
    ["send_ticks", "receive_ticks", "reply_entry_ticks"].forEach(k => integer(cycle[k], k));
    const start = cycle.send_ticks, received = cycle.receive_ticks, end = cycle.reply_entry_ticks;
    if (received < start || end <= received) throw new Error("Nonpositive or unordered IPC kernel window");
    const windowTicks = end - start;
    const activity = cycle.server_activity;
    const intervals = activity?.intervals || [];
    const segments = intervals.map((item, index) => {
      if (!STATES.includes(item.state)) throw new Error("Unsupported server state");
      integer(item.from_ticks, "state.from_ticks");
      integer(item.to_ticks, "state.to_ticks");
      if (item.from_ticks < received || item.to_ticks > end || item.to_ticks <= item.from_ticks) {
        throw new Error("Invalid state interval bounds");
      }
      return {
        index, state:item.state, startPct:percent(item.from_ticks-start,windowTicks),
        widthPct:percent(item.to_ticks-item.from_ticks,windowTicks),
        durationTicks:item.to_ticks-item.from_ticks,
        durationNs:ns(item.to_ticks-item.from_ticks, clockHz),
        sourceLine:item.state_transition_source_line ?? null,
        event:item.event ?? null,
      };
    });
    const overlaps = [];
    for (const ctx of (activity?.ready_context || [])) {
      for (const item of (ctx.clock_ist_running_intervals || [])) {
        integer(item.from_ticks,"IST from_ticks"); integer(item.to_ticks,"IST to_ticks");
        if (item.from_ticks < ctx.from_ticks || item.to_ticks > ctx.to_ticks ||
            item.from_ticks >= item.to_ticks) throw new Error("Unbounded clock IST interval");
        overlaps.push({name:item.name, startPct:percent(item.from_ticks-start,windowTicks),
          widthPct:percent(item.to_ticks-item.from_ticks,windowTicks),
          durationNs:ns(item.to_ticks-item.from_ticks,clockHz),
          sourceLine:item.run_source_line, endSourceLine:item.end_source_line});
      }
    }
    return {
      cycle:cycle.cycle, windowTicks, windowNs:ns(windowTicks,clockHz),
      receivePct:percent(received-start,windowTicks),
      markers:[{name:"MsgSend entry",percentage:0,line:cycle.send_source_line},
        {name:"server receive",percentage:percent(received-start,windowTicks),line:cycle.receive_source_line},
        {name:"reply syscall entry (not delivery)",percentage:100,line:cycle.reply_source_line}],
      segments, overlaps,
      serverCoverage:activity?.complete_state_coverage === true ? "observed_server_window" :
        activity ? "partial_server_window" : "unavailable_server_window",
      sourceCoverage:cycle.scheduler_state_confidence?.status ?? "legacy_unverified",
      displayOverlapWarning:overlaps.length === 0 &&
        (activity?.clock_ist_running_overlap_ticks ?? 0) > 0,
    };
  }

  function evidencePage(pair, filter = {}, page = 1, size = PAGE_SIZE) {
    if (!pair || !pair.baseline || !pair.degraded) throw new Error("A verified comparison is required");
    if (!Number.isSafeInteger(page) || page < 1 || !Number.isSafeInteger(size) || size < 1 || size > 100) {
      throw new Error("Invalid pagination");
    }
    const query = String(filter.query || "").toLowerCase().trim();
    const selector = query.match(/^(cycle|rcvid|line|source):\s*#?(\d+)$/);
    const exactHash = query.match(/^#(\d+)$/);
    const onlyMisses = filter.missesOnly === true;
    const indexes=[];
    for (let i=0;i<pair.baseline.cycles.length;i++) {
      const b=pair.baseline.cycles[i], a=pair.degraded.cycles[i];
      if (onlyMisses && !b.application_missed_deadline && !a.application_missed_deadline) continue;
      const lines = [b.send_source_line,b.receive_source_line,b.reply_source_line,
        a.send_source_line,a.receive_source_line,a.reply_source_line];
      if (exactHash && b.cycle !== Number(exactHash[1])) continue;
      if (selector) {
        const field=selector[1], value=Number(selector[2]);
        if (field==="cycle" && b.cycle!==value)continue;
        if (field==="rcvid" && b.server_rcvid!==value && a.server_rcvid!==value)continue;
        if ((field==="line" || field==="source") && !lines.includes(value))continue;
      } else if (!exactHash && query && ![b.cycle,b.server_rcvid,a.server_rcvid,...lines]
        .some(v=>String(v).includes(query))) continue;
      indexes.push(i);
    }
    const pageCount=Math.max(1,Math.ceil(indexes.length/size));
    const activePage=Math.min(page,pageCount);
    return {total:indexes.length, pageCount, page:activePage,
      indexes:indexes.slice((activePage-1)*size,activePage*size)};
  }

  // Public-facing exports contain ONLY aggregates, no PIDs, rcvids, raw ticks,
  // source lines, captured events, case-sensitive process labels or per-cycle data.
  function aggregate(pair) {
    const summary=comparison.publicSummary(pair);
    return {
      schema:SCHEMA, kind:"aggregate_only", causal_attribution_proven:false,
      reply_delivery_proven:false, qemu_wcet_guarantee:false,
      kernel_capture_completeness_proven:false,
      limitation:CAUTION,
      declared_relative_deadline_ns:summary.deadlineNs,
      baseline:summary.before, degraded:summary.after, delta:summary.delta,
    };
  }

  function safeCell(v) {
    const s=String(v ?? "");
    // Spreadsheet formula injection prevention when explicitly exporting CSV.
    const quoted=/^[\s]*[=+@-]/.test(s) ? "'"+s : s;
    return '"'+quoted.replaceAll('"','""')+'"';
  }
  function aggregateCsv(pair) {
    const s=aggregate(pair);const lines=[
      ["metric","baseline","degraded"],
      ["cycles",s.baseline.cycles,s.degraded.cycles],
      ["missed_deadlines",s.baseline.misses,s.degraded.misses],
      ["missed_percent",s.baseline.missedPercent,s.degraded.missedPercent],
      ["mean_call_ns",s.baseline.meanCallNs,s.degraded.meanCallNs],
      ["p95_call_ns",s.baseline.p95CallNs,s.degraded.p95CallNs],
      ["mean_ready_ns",s.baseline.meanReadyNs,s.degraded.meanReadyNs],
      ["mean_running_ns",s.baseline.meanRunningNs,s.degraded.meanRunningNs],
      ["mean_clock_ist_overlap_ns",s.baseline.meanClockIstOverlapNs,s.degraded.meanClockIstOverlapNs],
      ["trace_quality_status",s.baseline.traceQualityStatus,s.degraded.traceQualityStatus],
    ];
    return lines.map(row=>row.map(safeCell).join(",")).join("\r\n")+"\r\n";
  }
  function escapeHtml(text) {return String(text).replace(/[&<>"']/g, c=>({"&":"&amp;","<":"&lt;",">":"&gt;","\"":"&quot;","'":"&#39;"})[c]);}
  function reportHtml(pair) {
    const s=aggregate(pair);
    const fields=[
      ["Observed cycles",s.baseline.cycles,s.degraded.cycles],
      ["Missed deadlines",s.baseline.misses,s.degraded.misses],
      ["Miss rate",s.baseline.missedPercent.toFixed(2)+"%",s.degraded.missedPercent.toFixed(2)+"%"],
      ["Mean IPC call",millis(s.baseline.meanCallNs),millis(s.degraded.meanCallNs)],
      ["P95 IPC call",millis(s.baseline.p95CallNs),millis(s.degraded.p95CallNs)],
      ["Mean server RUNNING",s.baseline.meanRunningNs==null?"Not measured":millis(s.baseline.meanRunningNs),
        s.degraded.meanRunningNs==null?"Not measured":millis(s.degraded.meanRunningNs)],
      ["Mean server READY",s.baseline.meanReadyNs==null?"Not measured":millis(s.baseline.meanReadyNs),
        s.degraded.meanReadyNs==null?"Not measured":millis(s.degraded.meanReadyNs)],
      ["Capture quality",s.baseline.traceQualityStatus,s.degraded.traceQualityStatus],
    ];
    const body=fields.map(row=>"<tr>"+row.map(x=>"<td>"+escapeHtml(x)+"</td>").join("")+"</tr>").join("\n");
    return `<!doctype html>\n<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>QNX Deadline Inspector — offline aggregate report</title><style>body{font:16px/1.6 system-ui,sans-serif;color:#172534;max-width:940px;margin:auto;padding:35px}h1{font-size:26px}table{border-collapse:collapse;width:100%;margin:30px 0}td,th{border:1px solid #c7d0d8;padding:12px;text-align:left}th{background:#e8f0f5}.warn{border-left:4px solid #9a6a19;padding:15px;background:#fff7de}footer{font-size:13px;color:#425363}@media print{body{padding:0}.warn{break-inside:avoid}}</style></head><body><h1>QNX Deadline Inspector — before / after</h1><p>Application-declared relative deadline: ${escapeHtml(millis(s.declared_relative_deadline_ns))}. Only summarized observations are included. No kernel trace or source-line references are embedded.</p><table><thead><tr><th>Metric</th><th>Baseline</th><th>Degraded</th></tr></thead><tbody>${body}</tbody></table><section class="warn"><h2>Evidence and interpretation</h2><p>${escapeHtml(CAUTION)}</p><p>Capture beginning/end completeness has not been independently proven. An observed scheduler RUNNING state is not synonymous with user-mode execution. Statistics may describe QEMU/KVM conditions only.</p></section><footer>Generated offline in the browser. No network calls or telemetry. This document is an aggregate engineering report, not a safety certification.</footer></body></html>`;
  }

  function element(doc,tag,cls,text) {
    const e=doc.createElement(tag);
    if(cls)e.className=cls;
    if(text!==undefined)e.textContent=String(text);
    return e;
  }
  function download(doc,filename,text,type) {
    const blob=new Blob([text],{type});const url=URL.createObjectURL(blob);
    try{const a=element(doc,"a");a.href=url;a.download=filename;a.click();}
    finally{URL.revokeObjectURL(url);}
  }

  function init(doc) {
    const get=id=>doc.getElementById(id);
    const inputBefore=get("before"),inputAfter=get("after");
    if(!inputBefore||!inputAfter)return;
    const state={before:null,after:null,pair:null,page:1,selectedIndex:null};
    const banner=get("status"),error=get("error"),result=get("result");
    const query=get("filter"),misses=get("misses-only"),prev=get("prev"),next=get("next");
    const table=get("cycle-rows"),diagram=get("diagram"),details=get("timeline-details");
    const controls=[get("export-json"),get("export-csv"),get("export-html")];
    const sampleBtn=get("load-sample"), clearBtn=get("clear-data");
    const loadEpoch={before:0,after:0};
    let datasetMode="manual";
    const indicate=(which,label)=>{ const tag=get(which+"-state");if(tag)tag.textContent=label; };
    const ready=()=>Boolean(state.pair);
    function choose(index) {
      if(!ready())return;
      state.selectedIndex=index;
      const cycles=[state.pair.baseline.cycles[index],state.pair.degraded.cycles[index]];
      const runs=[state.pair.baseline,state.pair.degraded];
      diagram.replaceChildren();details.replaceChildren();
      get("selection").textContent="Cycle #"+cycles[0].cycle;
      cycles.forEach((c,i)=>{
        const d=timeline(c,runs[i].kernel_clock_hz);
        const block=element(doc,"section","lane");
        block.append(element(doc,"h3","",(i?"Degraded":"Baseline")+
          " · kernel send→reply entry "+millis(d.windowNs)));
        const track=element(doc,"div","kernel-track");
        track.setAttribute("role","img");
        track.setAttribute("aria-label",(i?"Degraded":"Baseline")+" QNX kernel timeline; "+
          d.segments.length+" known or unknown state intervals; "+d.overlaps.length+" bounded clock IST clips");
        for (const s of d.segments){
          const part=element(doc,"span","kernel-state state-"+s.state);
          part.style.left=s.startPct.toFixed(5)+"%";
          part.style.width=s.widthPct.toFixed(5)+"%";
          part.title=s.state.toUpperCase()+" "+millis(s.durationNs)+" · source line "+(s.sourceLine??"not recorded");
          track.append(part);
        }
        for(const m of d.markers){
          const marker=element(doc,"span","kernel-marker");marker.style.left=m.percentage.toFixed(5)+"%";
          marker.title=m.name+" · source line "+m.line;track.append(marker);
        }
        block.append(track);
        const overlay=element(doc,"div","kernel-overlay");
        overlay.setAttribute("aria-label","Bounded clock IST RUNNING intersections with server READY");
        for(const item of d.overlaps){const part=element(doc,"span","ist-part");
          part.style.left=item.startPct.toFixed(5)+"%";
          part.style.width=Math.max(.18,item.widthPct).toFixed(5)+"%";
          part.title=item.name+" · "+millis(item.durationNs)+" · lines "+item.sourceLine+"→"+item.endSourceLine;
          overlay.append(part);
        }
        block.append(overlay);
        block.append(element(doc,"p","note", "Blue=RUNNING · amber=READY · purple=BLOCKED · gray=UNOBSERVED. Red overlay=bounded clock-IST overlap (subset of READY, never additive). Kernel-only axis, not aligned with application CLOCK_MONOTONIC."));
        const prov=element(doc,"ul","evidence-list");
        for(const m of d.markers){prov.append(element(doc,"li","",m.name+": original trace line "+m.line));}
        for(const s of d.segments.slice(0,60)){
          prov.append(element(doc,"li","",s.state.toUpperCase()+" "+millis(s.durationNs)+
            " · origin "+(s.sourceLine==null?"not observed":"source line "+s.sourceLine)));
        }
        if(d.segments.length>60)prov.append(element(doc,"li","","Additional server state intervals omitted from display; aggregates retained."));
        if(d.displayOverlapWarning)prov.append(element(doc,"li","","Clock IST overlap is present in aggregate but its bounded source clips are unavailable for this view."));
        details.append(element(doc,"h3","",i?"Degraded evidence":"Baseline evidence"));
        details.append(prov);
        block.append(element(doc,"p","note", "Scheduler coverage: "+d.sourceCoverage+". Server window: "+d.serverCoverage+". Source data do not prove the reply reached the client."));
        diagram.append(block);
      });
      get("selected-context").textContent=CAUTION;
      const rows=Array.from(table.children);
      rows.forEach(r=>{
        const active=Number(r.dataset.index)===index;
        r.classList.toggle("is-selected",active);
        const button=r.querySelector("button");
        if(button) { if(active) button.setAttribute("aria-current","true");
          else button.removeAttribute("aria-current"); }
      });
    }
    function updateRows() {
      if(!ready())return;
      const pg=evidencePage(state.pair,{query:query.value,missesOnly:misses.checked},state.page);
      state.page=pg.page;
      table.replaceChildren();
      for(const index of pg.indexes){
        const b=state.pair.baseline.cycles[index],a=state.pair.degraded.cycles[index];
        const tr=element(doc,"tr","");tr.dataset.index=String(index);
        const cells=["#"+b.cycle,b.application_missed_deadline?"MISSED":"Met",
          a.application_missed_deadline?"MISSED":"Met",millis(b.application_execution_ns),
          millis(a.application_execution_ns),millis(a.application_execution_ns-b.application_execution_ns),
          String(b.send_source_line)+"→"+b.reply_source_line,
          String(a.send_source_line)+"→"+a.reply_source_line];
        const first=element(doc,"td");
        const inspect=element(doc,"button","cycle-select",cells[0]);
        inspect.type="button";inspect.setAttribute("aria-label","Inspect QNX cycle "+b.cycle);
        inspect.addEventListener("click",()=>choose(index));
        inspect.addEventListener("keydown",ev=>{
          if(ev.key==="ArrowDown"||ev.key==="ArrowUp"){
            ev.preventDefault();const rows=Array.from(table.children),at=rows.indexOf(tr);
            const target=rows[Math.max(0,Math.min(rows.length-1,at+(ev.key==="ArrowDown"?1:-1)))];
            target.querySelector("button").focus();
          }
        });
        first.append(inspect);tr.append(first);
        for(const value of cells.slice(1))tr.append(element(doc,"td","",value));
        table.append(tr);
      }
      get("page-info").textContent=pg.total+" matching cycles · page "+pg.page+"/"+pg.pageCount;
      prev.disabled=pg.page===1;next.disabled=pg.page===pg.pageCount;
      if(pg.indexes.length===0){diagram.replaceChildren();details.replaceChildren();get("selection").textContent="No matching cycles";}
      else if(state.selectedIndex===null || !pg.indexes.includes(state.selectedIndex))choose(pg.indexes[0]);
      else choose(state.selectedIndex);
    }
    function show(pair){
      state.pair=pair;state.page=1;state.selectedIndex=null;
      result.hidden=false;controls.forEach(x=>x.disabled=false);
      get("kpi-baseline").textContent=pair.before.misses+" / "+pair.before.cycles;
      get("kpi-degraded").textContent=pair.after.misses+" / "+pair.after.cycles;
      get("kpi-baseline-foot").textContent=pair.before.missedPercent.toFixed(1)+"% missed";
      get("kpi-degraded-foot").textContent=pair.after.missedPercent.toFixed(1)+"% missed";
      get("kpi-latency").textContent=millis(pair.after.meanCallNs);
      get("kpi-latency-foot").textContent="Baseline "+millis(pair.before.meanCallNs);
      get("kpi-deadline").textContent=millis(pair.deadlineNs);
      get("quality-note").textContent="Quality: "+pair.before.traceQualityStatus+" / "+pair.after.traceQualityStatus+".";
      const text="Baseline "+pair.before.misses+"/"+pair.before.cycles+" misses; degraded "+
        pair.after.misses+"/"+pair.after.cycles+". Mean IPC call "+millis(pair.before.meanCallNs)+
        "→"+millis(pair.after.meanCallNs)+". Trace evidence: "+pair.before.traceQualityStatus+
        " / "+pair.after.traceQualityStatus+".";
      get("headline").textContent=text;
      query.value="";misses.checked=false;updateRows();
    }
    function reset() {
      loadEpoch.before++;loadEpoch.after++;
      datasetMode="manual";
      state.before=null;state.after=null;state.pair=null;
      state.page=1;state.selectedIndex=null;
      result.hidden=true;error.hidden=true;controls.forEach(x=>x.disabled=true);
      inputBefore.value="";inputAfter.value="";
      indicate("before","Not loaded");indicate("after","Not loaded");
      banner.textContent="Select two campaign exports to start analysis.";
    }
    function analyzePair(scrollToResults=false) {
      if(!state.before || !state.after)return;
      const pair=comparison.compareAssociations(state.before,state.after);
      show(pair);
      banner.textContent="Analysis ready — "+pair.before.cycles+" paired QNX cycles, processed locally.";
      if (scrollToResults) get("result").scrollIntoView?.({block:"start",behavior:"instant"});
    }
    async function load(which,file){
      if(datasetMode==="sample") {
        state.before=null;state.after=null;datasetMode="manual";
        indicate("before","Not loaded");indicate("after","Not loaded");
      }
      const epoch=++loadEpoch[which];
      error.hidden=true;
      state.pair=null;result.hidden=true;controls.forEach(x=>x.disabled=true);
      if(!file){state[which]=null;indicate(which,"Not loaded");banner.textContent="Select both campaign files.";return;}
      banner.textContent="Validating "+(which==="before"?"baseline":"degraded")+" evidence…";
      try{
        if(file.size>MAX_FILE_BYTES)throw new Error("File exceeds 32 MiB local limit.");
        const json=JSON.parse(await file.text());
        const validated=strict.validateAssociation(json);
        if(epoch!==loadEpoch[which])return;
        state[which]=validated;
        indicate(which,(file.name || "Local dataset")+" · verified");
        banner.textContent=(which==="before"?"Baseline":"Degraded")+" validated. "+
          (state.before && state.after ? "Comparing cycles…":"Select the other campaign.");
        analyzePair(true);
      }catch(err){
        if(epoch!==loadEpoch[which])return;
        state[which]=null;
        indicate(which,"Invalid file");
        banner.textContent="Validation failed. Review the message below.";
        error.hidden=false;error.textContent="Unable to load QNX evidence: "+err.message;
      }
    }
    inputBefore.addEventListener("change",e=>load("before",e.target.files?.[0]));
    inputAfter.addEventListener("change",e=>load("after",e.target.files?.[0]));
    clearBtn?.addEventListener("click",reset);
    const sample = typeof window!=="undefined" ? window.DeadlineDemoSamples : null;
    if(sample?.baseline && sample?.degraded) {
      if(sampleBtn) {
        sampleBtn.hidden=false;
        sampleBtn.addEventListener("click",()=>{
          try{
            loadEpoch.before++;loadEpoch.after++;
            datasetMode="sample";
            state.before=strict.validateAssociation(sample.baseline);
            state.after=strict.validateAssociation(sample.degraded);
            indicate("before","QNX sample · 4 cycles");
            indicate("after","QNX sample · 4 cycles");
            error.hidden=true;
            analyzePair();
          }catch(err){error.hidden=false;error.textContent="Unable to open sample: "+err.message;}
        });
      }
      // Public demo bundle opens immediately with REAL curated QNX sample data;
      // raw user traces are never persisted or transmitted.
      sampleBtn?.click();
    }
    query.addEventListener("input",()=>{state.page=1;updateRows()});
    misses.addEventListener("change",()=>{state.page=1;updateRows()});
    prev.addEventListener("click",()=>{state.page--;updateRows()});
    next.addEventListener("click",()=>{state.page++;updateRows()});
    get("export-json").addEventListener("click",()=>ready()&&download(doc,"qnx-aggregate.json",
      JSON.stringify(aggregate(state.pair),null,2)+"\n","application/json"));
    get("export-csv").addEventListener("click",()=>ready()&&download(doc,"qnx-aggregate.csv",
      aggregateCsv(state.pair),"text/csv;charset=utf-8"));
    get("export-html").addEventListener("click",()=>ready()&&download(doc,"qnx-report.html",
      reportHtml(state.pair),"text/html;charset=utf-8"));
  }
  return {timeline,evidencePage,aggregate,aggregateCsv,reportHtml,escapeHtml,init,PAGE_SIZE,CAUTION};
});