/* Deadline Inspector: purely local, evidence-preserving two-run viewer. */
(function (root, factory) {
  "use strict";
  const validation = typeof module === "object" && module.exports
    ? require("./cycle-viewer.js") : root.DeadlineCycleViewer;
  const api = factory(validation);
  if (typeof module === "object" && module.exports) module.exports = api;
  // Shared strict comparator for the independent workbench page.
  if (typeof window !== "undefined") window.DeadlineCompareViewer = api;
  if (typeof document !== "undefined") api.init(document);
})(typeof globalThis !== "undefined" ? globalThis : this, function (validation) {
  "use strict";
  if (!validation) throw new Error("Strict QNX cycle validator is unavailable.");

  function mean(values) {
    return values.reduce((sum, value) => sum + value, 0) / values.length;
  }
  function quantile(values, q) {
    const sorted = [...values].sort((a, b) => a - b);
    return sorted[Math.ceil(sorted.length * q) - 1];
  }
  function runStats(run) {
    const cycles = run.cycles;
    const allHaveStates = cycles.every(c => c.server_activity &&
      c.server_activity.complete_state_coverage === true);
    const allHaveClockOverlap = allHaveStates && cycles.every(c =>
      Number.isSafeInteger(c.server_activity.clock_ist_running_overlap_ns));
    const allHaveSensitivity = allHaveStates && cycles.every(c =>
      c.deadline_sensitivity && c.deadline_sensitivity.method === "arithmetic_subtraction_only" &&
      c.deadline_sensitivity.causal_counterfactual_proven === false);
    return {
      cycles: cycles.length,
      misses: cycles.filter(c => c.application_missed_deadline).length,
      missedPercent: 100 * cycles.filter(c => c.application_missed_deadline).length / cycles.length,
      meanCallNs: mean(cycles.map(c => c.application_execution_ns)),
      p95CallNs: quantile(cycles.map(c => c.application_execution_ns), 0.95),
      meanStartLagNs: mean(cycles.map(c => c.application_start_lag_ns)),
      meanSignedLatenessNs: mean(cycles.map(c => c.application_deadline_lateness_ns)),
      meanRunningNs: allHaveStates ? mean(cycles.map(c => c.server_activity.running_ns)) : null,
      meanReadyNs: allHaveStates ? mean(cycles.map(c => c.server_activity.ready_ns)) : null,
      meanClockIstOverlapNs: allHaveClockOverlap ?
        mean(cycles.map(c => c.server_activity.clock_ist_running_overlap_ns)) : null,
      missesAfterSubtractingReady: allHaveSensitivity ?
        cycles.filter(c => c.deadline_sensitivity.still_missed_minus_ready).length : null,
      hasCompleteServerStates: allHaveStates,
      hasCompleteClockIstEvidence: allHaveClockOverlap,
      hasCompleteSensitivity: allHaveSensitivity,
      warnings: run.parser_warnings_global + run.ipc_warnings_global,
      traceQualityStatus: run.trace_quality?.status ?? "unverified_legacy_export",
      bufferContinuityObserved: run.trace_quality?.buffer_continuity_observed ?? null,
      method: run.method,
    };
  }
  function compareAssociations(baselineJson, degradedJson) {
    // Both inputs are independently validated by the existing strict validator.
    const baseline = validation.validateAssociation(baselineJson);
    const degraded = validation.validateAssociation(degradedJson);
    if (!baseline.instrumented_cycle_identity || !degraded.instrumented_cycle_identity) {
      throw new Error("Two independently ClockCycles-bracketed runs are required for a verified comparison.");
    }
    if (baseline.declared_relative_deadline_ns !== degraded.declared_relative_deadline_ns) {
      throw new Error("Different application deadlines: the campaigns are not directly comparable.");
    }
    if (baseline.cycles.length !== degraded.cycles.length ||
        baseline.cycles.some((c, i) => c.cycle !== degraded.cycles[i].cycle)) {
      throw new Error("Different cycle numbering or sample counts: refuse a misleading paired view.");
    }
    const before = runStats(baseline);
    const after = runStats(degraded);
    return {
      schema: "deadline-inspector.qnx-comparison.v1",
      evidence_kind: "descriptive_comparison_only",
      deadline_causality_proven: false,
      reply_delivery_proven: false,
      qemu_wcet_guarantee: false,
      deadlineNs: baseline.declared_relative_deadline_ns,
      baseline, degraded, before, after,
      delta: {
        missedPercentagePoints: after.missedPercent - before.missedPercent,
        meanCallNs: after.meanCallNs - before.meanCallNs,
        p95CallNs: after.p95CallNs - before.p95CallNs,
        meanStartLagNs: after.meanStartLagNs - before.meanStartLagNs,
        meanSignedLatenessNs: after.meanSignedLatenessNs - before.meanSignedLatenessNs,
        meanReadyNs: before.meanReadyNs === null || after.meanReadyNs === null
          ? null : after.meanReadyNs - before.meanReadyNs,
        meanRunningNs: before.meanRunningNs === null || after.meanRunningNs === null
          ? null : after.meanRunningNs - before.meanRunningNs,
        meanClockIstOverlapNs: before.meanClockIstOverlapNs === null || after.meanClockIstOverlapNs === null
          ? null : after.meanClockIstOverlapNs - before.meanClockIstOverlapNs,
      },
    };
  }
  // Export aggregates only: do not emit raw trace excerpts or source-line metadata.
  function publicSummary(result) {
    const {schema, evidence_kind, deadline_causality_proven,
      reply_delivery_proven, qemu_wcet_guarantee, deadlineNs, before, after, delta} = result;
    return {schema, evidence_kind, deadline_causality_proven,
      reply_delivery_proven, qemu_wcet_guarantee, deadlineNs, before, after, delta};
  }
  function formatNs(ns) {
    return ns === null ? "Not measured" : (ns / 1e6).toFixed(3) + " ms";
  }
  function el(doc, tag, cls, value) {
    const result = doc.createElement(tag);
    if (cls) result.className = cls;
    if (value !== undefined) result.textContent = String(value);
    return result;
  }
  function init(doc) {
    const fileA = doc.getElementById("baseline-file");
    const fileB = doc.getElementById("degraded-file");
    if (!fileA || !fileB) return;
    const state = {baseline:null, degraded:null, comparison:null};
    const byId = id => doc.getElementById(id);
    const status = byId("status");
    const panel = byId("results");
    const error = byId("error");
    const button = byId("export-summary");
    function detail(result, index) {
      const a = result.baseline.cycles[index], b = result.degraded.cycles[index];
      const out = byId("detail");
      out.replaceChildren();
      out.append(el(doc,"h3","", "Cycle #" + a.cycle + " — original QNX source lines"));
      for (const [title, c] of [["Baseline", a],["Degraded", b]]) {
        const info = c.server_activity;
        out.append(el(doc,"p","",title + ": send " + c.send_source_line +
          " → receive " + c.receive_source_line + " → reply syscall entry " + c.reply_source_line +
          "; rcvid=" + c.server_rcvid +
          "; server READY=" + (info ? formatNs(info.ready_ns) : "not observed") +
          "; scheduler coverage=" + (c.scheduler_state_confidence?.status ?? "unverified legacy evidence") +
          (c.scheduler_state_confidence?.unavailable_reason ?
            " (" + c.scheduler_state_confidence.unavailable_reason + ")" : "")));
      }
      out.append(el(doc,"p","muted","Original trace line references are observational evidence, not proof of reply delivery, scheduling cause or priority inversion."));
    }
    function render(result) {
      panel.hidden = false;
      const cards = byId("cards");
      cards.replaceChildren();
      const entries = [
        ["Application deadlines missed",result.before.misses + "/" + result.before.cycles,
          result.after.misses + "/" + result.after.cycles],
        ["Mean synchronous call",formatNs(result.before.meanCallNs),formatNs(result.after.meanCallNs)],
        ["95th percentile call",formatNs(result.before.p95CallNs),formatNs(result.after.p95CallNs)],
        ["Mean server RUNNING",formatNs(result.before.meanRunningNs),formatNs(result.after.meanRunningNs)],
        ["Mean server READY",formatNs(result.before.meanReadyNs),formatNs(result.after.meanReadyNs)],
        ["Mean bounded clock-IST overlap",formatNs(result.before.meanClockIstOverlapNs),formatNs(result.after.meanClockIstOverlapNs)],
      ];
      for (const [label, a, b] of entries) {
        const card=el(doc,"div","metric");
        card.append(el(doc,"h3","",label));
        card.append(el(doc,"p","", "Baseline: " + a));
        card.append(el(doc,"p","", "Degraded: " + b));
        cards.append(card);
      }
      byId("sample-note").textContent =
        "Observed " + result.before.cycles + "+" + result.after.cycles +
        " cycles. Identical 2-run deadline specification and explicit ClockCycles identity. " +
        "" + (result.before.warnings + result.after.warnings) + " global parser/IPC warnings. " +
        "Trace quality: baseline " + result.before.traceQualityStatus +
        ", degraded " + result.after.traceQualityStatus + ". " +
        "An observed RUNNING state is not pure user-mode work.";
      const tbody=byId("rows");
      tbody.replaceChildren();
      result.baseline.cycles.forEach((c, index) => {
        const other=result.degraded.cycles[index];
        const tr=el(doc,"tr","");
        for (const text of [c.cycle, c.application_missed_deadline ? "MISSED" : "Met",
          other.application_missed_deadline ? "MISSED" : "Met",
          formatNs(c.application_execution_ns), formatNs(other.application_execution_ns),
          formatNs(other.application_execution_ns-c.application_execution_ns),
          c.send_source_line + " → " + c.reply_source_line,
          other.send_source_line + " → " + other.reply_source_line]) {
          tr.append(el(doc,"td","",text));
        }
        tr.tabIndex=0; tr.setAttribute("role","button");
        const choose=()=>detail(result,index);
        tr.addEventListener("click",choose);
        tr.addEventListener("keydown",ev=>{
          if (ev.key === "Enter" || ev.key === " ") { ev.preventDefault(); choose(); }
        });
        tbody.append(tr);
      });
      detail(result,0);
      button.disabled=false;
    }
    async function load(which,file) {
      error.hidden=true;
      panel.hidden=true;
      button.disabled=true;
      state.comparison=null;
      if (!file) {state[which]=null;return;}
      try {
        if (file.size > 32*1024*1024) throw new Error("File exceeds the 32 MB local limit.");
        state[which]=validation.validateAssociation(JSON.parse(await file.text()));
        status.textContent="Loaded " + (state.baseline ? "baseline" : "") +
          (state.degraded ? " degraded" : "") + ". Select both files to compare.";
        if (state.baseline && state.degraded) {
          state.comparison=compareAssociations(state.baseline,state.degraded);
          render(state.comparison);
          status.textContent="Verified anchored comparison — no network upload.";
        }
      } catch (e) {
        state[which]=null;
        error.textContent="Cannot compare these files: " + e.message;
        error.hidden=false;
      }
    }
    fileA.addEventListener("change", e=>load("baseline",e.target.files?.[0]));
    fileB.addEventListener("change", e=>load("degraded",e.target.files?.[0]));
    const publicSamples=typeof window!=="undefined" ? window.DeadlineDemoSamples : null;
    if(publicSamples?.baseline && publicSamples?.degraded) {
      try {
        state.baseline=validation.validateAssociation(publicSamples.baseline);
        state.degraded=validation.validateAssociation(publicSamples.degraded);
        state.comparison=compareAssociations(state.baseline,state.degraded);
        render(state.comparison);
        status.textContent="QNX sample analysis loaded · local only";
      } catch(e) {
        error.textContent="Cannot load public sample: "+e.message;
        error.hidden=false;
      }
    }
    button.addEventListener("click",()=>{
      if (!state.comparison) return;
      const blob=new Blob([JSON.stringify(publicSummary(state.comparison),null,2)+"\n"],
        {type:"application/json"});
      const url=URL.createObjectURL(blob);
      try {
        const a=el(doc,"a"); a.href=url;
        a.download="qnx-deadline-comparison-summary.json";
        a.click();
      } finally { URL.revokeObjectURL(url); }
    });
  }
  return {compareAssociations, publicSummary, formatNs, init};
});