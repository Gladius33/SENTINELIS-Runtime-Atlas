(function () {
  "use strict";
  const SCHEMA = "deadline-inspector.qnx-cycle-association.v1";

  function int(value, name, signed = false) {
    if (!Number.isSafeInteger(value) || (!signed && value < 0)) {
      throw new Error("Invalid integer: " + name);
    }
  }
  function validateTraceQuality(d) {
    // Optional in older v1 exports; absence must never be interpreted as
    // evidence that capture is complete or contains zero dropped buffers.
    if (d.trace_quality == null) return;
    const q = d.trace_quality;
    if (!q || typeof q !== "object" || Array.isArray(q) ||
        q.schema !== "deadline-inspector.qnx-trace-quality.v1" ||
        !["limited", "observed_no_defects"].includes(q.status) ||
        q.association_eligible !== true ||
        !Array.isArray(q.source_issues) || q.source_issues.length !== 0 ||
        q.source_issues_truncated !== false ||
        !Array.isArray(q.limitations) || q.limitations.length < 2 ||
        q.limitations.length > 10 ||
        q.limitations.some(x => typeof x !== "string" || !x || x.length > 250)) {
      throw new Error("Invalid or overstated trace quality claim.");
    }
    for (const key of ["event_count", "kernel_clock_hz", "declared_cpu_count",
      "control_buffer_records", "missing_buffer_sequences", "parser_warning_count",
      "ipc_warning_count", "ipc_pending_chain_count", "ipc_ambiguous_chain_count",
      "source_issue_count"]) {
      int(q[key], "trace_quality." + key);
    }
    if (q.event_count === 0 || q.kernel_clock_hz !== d.kernel_clock_hz ||
        q.declared_cpu_count === 0 || q.source_issue_count !== 0 ||
        q.parser_warning_count !== d.parser_warnings_global ||
        q.ipc_warning_count !== d.ipc_warnings_global ||
        q.missing_buffer_sequences !== 0 ||
        q.buffer_continuity_observed !== (q.control_buffer_records > 0)) {
      throw new Error("Trace quality fields contradict observed header or global warnings.");
    }
    const limited = q.control_buffer_records === 0 ||
      q.ipc_pending_chain_count > 0 || q.ipc_ambiguous_chain_count > 0 ||
      q.ipc_warning_count > 0;
    if (q.status !== (limited ? "limited" : "observed_no_defects")) {
      throw new Error("Trace continuity or partial IPC evidence is overstated.");
    }
  }

  function validateAssociation(d) {
    if (!d || typeof d !== "object" || Array.isArray(d) || d.schema !== SCHEMA) {
      throw new Error("Expected a cycle-association JSON v1 file.");
    }
    int(d.server_pid, "server_pid");
    int(d.kernel_clock_hz, "kernel_clock_hz");
    int(d.declared_relative_deadline_ns, "declared_relative_deadline_ns");
    if (d.kernel_clock_hz === 0 || d.declared_relative_deadline_ns === 0 || d.server_pid === 0) {
      throw new Error("Frequency, deadline and server PID must be positive.");
    }
    const anchored = d.method === "clockcycles_bracketed_identity";
    if (!(anchored || d.method === "unverified_sequence_candidate") ||
        d.instrumented_cycle_identity !== anchored ||
        d.deadline_causality_proven !== false ||
        d.reply_delivery_proven !== false) {
      throw new Error("Unsupported correspondence method or confidence claim.");
    }
    if (!Array.isArray(d.cycles) || d.cycles.length < 4 || d.cycles.length > 100000) {
      throw new Error("Expected at least four and at most 100,000 cycles.");
    }
    int(d.max_clock_residual_ns, "max_clock_residual_ns");
    int(d.max_duration_disagreement_ns, "max_duration_disagreement_ns");
    int(d.parser_warnings_global, "parser_warnings_global");
    int(d.ipc_warnings_global, "ipc_warnings_global");
    validateTraceQuality(d);

    d.cycles.forEach((c, i) => {
      [
        "cycle", "application_execution_ns", "application_start_lag_ns",
        "application_deadline_lateness_ns", "kernel_send_to_reply_entry_ns",
        "duration_disagreement_ns", "server_rcvid", "send_ticks",
        "receive_ticks", "reply_entry_ticks", "send_source_line",
        "receive_source_line", "reply_source_line"
      ].forEach((key) => int(c[key], "cycles[" + i + "]." + key,
        key === "application_start_lag_ns" || key === "application_deadline_lateness_ns" || key === "duration_disagreement_ns"));
      if (c.cycle === 0 || c.send_source_line === 0 || c.receive_source_line === 0 || c.reply_source_line === 0) {
        throw new Error("Missing cycle or source lines.");
      }
      if (i && c.cycle !== d.cycles[i - 1].cycle + 1) throw new Error("Noncontiguous cycles.");
      if (typeof c.application_missed_deadline !== "boolean" ||
          c.application_missed_deadline !== (c.application_deadline_lateness_ns > 0) ||
          c.application_start_lag_ns + c.application_execution_ns -
            d.declared_relative_deadline_ns !== c.application_deadline_lateness_ns) {
        throw new Error("Application deadline measurements are inconsistent.");
      }
      if (c.send_ticks > c.receive_ticks || c.receive_ticks > c.reply_entry_ticks ||
          c.kernel_send_to_reply_entry_ns < 0 || c.kernel_send_to_reply_entry_ns > 3600e9) {
        throw new Error("Kernel event ordering is invalid.");
      }

      if (c.duration_disagreement_ns !== c.kernel_send_to_reply_entry_ns - c.application_execution_ns) {
        throw new Error("Kernel/application duration delta is inconsistent.");
      }

      if (c.server_activity != null) {
        const a = c.server_activity;
        [
          "thread_tid", "reception_to_reply_entry_ticks",
          "running_ticks", "ready_ticks", "blocked_ticks", "unobserved_ticks",
          "running_ns", "ready_ns", "blocked_ns", "unobserved_ns"
        ].forEach((key) => int(a[key], "server_activity." + key));
        if (a.thread_tid === 0 || typeof a.complete_state_coverage !== "boolean" ||
            !Array.isArray(a.intervals) || a.intervals.length > 2000) {
          throw new Error("Invalid server scheduler state evidence.");
        }
        if (a.reception_to_reply_entry_ticks !== c.reply_entry_ticks - c.receive_ticks ||
            a.running_ticks + a.ready_ticks + a.blocked_ticks + a.unobserved_ticks
              !== a.reception_to_reply_entry_ticks ||
            a.complete_state_coverage !== (a.unobserved_ticks === 0)) {
          throw new Error("Server state durations do not cover the IPC processing window.");
        }
        const totals = {running:0, ready:0, blocked:0, unobserved:0};
        let cursor = c.receive_ticks;
        for (const s of a.intervals) {
          if (!(s.state in totals)) throw new Error("Unknown server thread state.");
          int(s.from_ticks, "state interval start");
          int(s.to_ticks, "state interval end");
          if (s.from_ticks !== cursor || s.to_ticks <= s.from_ticks) {
            throw new Error("State intervals overlap, have gaps or are out of order.");
          }
          if (s.state_transition_source_line != null)
            int(s.state_transition_source_line, "state source line");
          if (s.event != null && (typeof s.event !== "string" || s.event.length > 64))
            throw new Error("Invalid source event name.");
          totals[s.state] += s.to_ticks - s.from_ticks;
          cursor = s.to_ticks;
        }
        if (cursor !== c.reply_entry_ticks ||
            totals.running !== a.running_ticks || totals.ready !== a.ready_ticks ||
            totals.blocked !== a.blocked_ticks || totals.unobserved !== a.unobserved_ticks) {
          throw new Error("Reported server activity differs from observed state segments.");
        }

        // Context observations never imply a proven scheduling root cause.
        // Older cycle-association v1 exports may not have this optional field.
        if (a.ready_context != null) {
          const readySegments = a.intervals.filter((part) => part.state === "ready");
          if (!Array.isArray(a.ready_context) ||
              a.ready_context.length !== readySegments.length) {
            throw new Error("READY context must correspond to every READY segment.");
          }
          a.ready_context.forEach((context, index) => {
            const segment = readySegments[index];
            int(context.from_ticks, "READY context start");
            int(context.to_ticks, "READY context end");
            if (context.from_ticks !== segment.from_ticks ||
                context.to_ticks !== segment.to_ticks ||
                context.state_transition_source_line !== segment.state_transition_source_line ||
                context.causality_proven !== false) {
              throw new Error("READY context/source mismatch or unsupported causal claim.");
            }
            if (context.candidate_cpu !== null) {
              int(context.candidate_cpu, "candidate CPU");
            }
            if (!Array.isArray(context.peer_running_events) ||
                !Array.isArray(context.interrupt_events) ||
                !Array.isArray(context.preceding_interrupt_events) ||
                context.peer_running_events.length > 16 ||
                context.interrupt_events.length > 16 ||
                context.preceding_interrupt_events.length > 16 ||
                typeof context.truncated !== "boolean") {
              throw new Error("Invalid READY context event arrays.");
            }
            int(context.peer_running_event_count, "peer running event count");
            int(context.interrupt_event_count, "interrupt event count");
            int(context.preceding_interrupt_event_count, "preceding interrupt count");
            int(context.preceding_interrupt_lookback_ticks, "interrupt lookback ticks");
            if (context.preceding_interrupt_lookback_ticks !==
                Math.floor(d.kernel_clock_hz * 10000 / 1e9)) {
              throw new Error("Invalid preceding interrupt lookback window.");
            }
            if (context.peer_running_event_count < context.peer_running_events.length ||
                context.interrupt_event_count < context.interrupt_events.length ||
                context.preceding_interrupt_event_count < context.preceding_interrupt_events.length ||
                context.truncated !== (
                  context.peer_running_event_count > context.peer_running_events.length ||
                  context.interrupt_event_count > context.interrupt_events.length ||
                  context.preceding_interrupt_event_count > context.preceding_interrupt_events.length
                )) {
              throw new Error("READY context counts do not match disclosed events.");
            }
            const anyInterrupt = context.interrupt_event_count + context.preceding_interrupt_event_count;
            const expected = context.candidate_cpu === null
              ? "cpu_context_unverified"
              : context.peer_running_event_count && anyInterrupt
              ? "peer_and_interrupt_events_observed"
              : context.peer_running_event_count ? "peer_running_event_observed"
              : anyInterrupt ? "interrupt_event_observed" : "unresolved";
            if (context.classification !== expected ||
                (context.candidate_cpu === null &&
                  (context.peer_running_event_count || anyInterrupt))) {
              throw new Error("Invalid READY context classification.");
            }

            if (context.clock_ist_running_overlap_ticks != null) {
              int(context.clock_ist_running_overlap_ticks, "clock IST overlap ticks");
              int(context.clock_ist_interval_count, "clock IST interval count");
              if (!Array.isArray(context.clock_ist_running_intervals) ||
                  context.clock_ist_running_intervals.length > 16 ||
                  context.clock_ist_interval_count < context.clock_ist_running_intervals.length ||
                  context.clock_ist_running_overlap_ticks > context.to_ticks - context.from_ticks ||
                  (context.candidate_cpu === null && context.clock_ist_running_overlap_ticks !== 0) ||
                  (context.clock_ist_interval_count > context.clock_ist_running_intervals.length && !context.truncated)) {
                throw new Error("Invalid bounded clock IST overlap.");
              }
              const bounded = [];
              for (const part of context.clock_ist_running_intervals) {
                for (const k of ["pid", "tid", "run_source_line", "end_source_line", "from_ticks", "to_ticks"]) {
                  int(part[k], "clock IST " + k);
                }
                if (part.pid === 0 || part.run_source_line === 0 ||
                    part.end_source_line === 0 || !/^clock_cpu_[0-9]+$/.test(part.name) ||
                    part.from_ticks < context.from_ticks || part.to_ticks > context.to_ticks ||
                    part.from_ticks >= part.to_ticks) {
                  throw new Error("Invalid clock IST source interval.");
                }
                bounded.push([part.from_ticks, part.to_ticks]);
              }
              bounded.sort((a, b) => a[0] - b[0]);
              let covered = 0, first = null, last = null;
              for (const [start, end] of bounded) {
                if (first === null) { first = start; last = end; }
                else if (start <= last) last = Math.max(last, end);
                else { covered += last - first; first = start; last = end; }
              }
              if (first !== null) covered += last - first;
              if (covered > context.clock_ist_running_overlap_ticks ||
                  (!context.truncated &&
                    covered !== context.clock_ist_running_overlap_ticks)) {
                throw new Error("Clock IST source intervals disagree with bounded overlap.");
              }
            }
            for (const [events, kind] of [
              [context.peer_running_events, "THREAD"],
              [context.interrupt_events, "INT"],
              [context.preceding_interrupt_events, "INT_PRIOR"]
            ]) {
              for (const event of events) {
                int(event.source_line, "context source line");
                int(event.clock_ticks, "context event tick");
                if (event.source_line === 0 ||
                    (kind === "INT_PRIOR"
                      ? event.clock_ticks < Math.max(0, context.from_ticks -
                          context.preceding_interrupt_lookback_ticks) ||
                        event.clock_ticks >= context.from_ticks
                      : event.clock_ticks < context.from_ticks ||
                        event.clock_ticks >= context.to_ticks) ||
                    typeof event.name !== "string" || event.name.length > 64 ||
                    (kind === "THREAD"
                      ? event.class !== "THREAD" || event.name !== "THRUNNING"
                      : !(["INT_ENTR", "INT_EXIT"].includes(event.class) ||
                        (event.class === "INTERRUPT" && event.name === "INT_DELIVER")))) {
                  throw new Error("Invalid READY context source event.");
                }
                for (const key of ["pid", "tid", "priority"]) {
                  if (event[key] !== null) int(event[key], "context event " + key);
                }
              }
            }
          });
        }
        if (a.clock_ist_running_overlap_ticks != null) {
            int(a.clock_ist_running_overlap_ticks, "server clock IST overlap ticks");
            int(a.clock_ist_running_overlap_ns, "server clock IST overlap ns");
            const bySegments = a.ready_context.reduce((sum, c) =>
              sum + c.clock_ist_running_overlap_ticks, 0);
            if (bySegments !== a.clock_ist_running_overlap_ticks ||
                a.clock_ist_running_overlap_ticks > a.ready_ticks ||
                Math.abs(a.clock_ist_running_overlap_ns -
                  Math.floor(a.clock_ist_running_overlap_ticks * 1e9 / d.kernel_clock_hz)) > 1) {
              throw new Error("Server clock IST total disagrees with READY evidence.");
            }
        }
      }
      if (c.scheduler_state_confidence != null) {
        const confidence = c.scheduler_state_confidence;
        const a = c.server_activity;
        const expected = !a ? "unavailable" : a.complete_state_coverage
          ? "observed_full_window" : "observed_partial_window";
        if (confidence.status !== expected || confidence.causal_explanation_proven !== false ||
            (a ? confidence.unobserved_ticks !== a.unobserved_ticks ||
              confidence.unavailable_reason !== null :
              confidence.unobserved_ticks !== null ||
              typeof confidence.unavailable_reason !== "string" ||
              confidence.unavailable_reason.length === 0 ||
              confidence.unavailable_reason.length > 500)) {
          throw new Error("Scheduler-state confidence overstates incomplete evidence.");
        }
      }
      if (c.deadline_sensitivity != null) {
        const q = c.deadline_sensitivity, a = c.server_activity;
        if (!d.instrumented_cycle_identity || !a || !a.complete_state_coverage ||
            q.method !== "arithmetic_subtraction_only" ||
            q.causal_counterfactual_proven !== false) {
          throw new Error("Unsupported per-cycle deadline sensitivity confidence.");
        }
        [
          "removed_observed_ready_ns", "lateness_minus_ready_ns",
          "removed_clock_ist_overlap_ns", "lateness_minus_clock_ist_overlap_ns"
        ].forEach(k => int(q[k], "deadline sensitivity." + k,
          k.startsWith("lateness_minus")));
        if (q.removed_observed_ready_ns !== a.ready_ns ||
            q.removed_clock_ist_overlap_ns !== a.clock_ist_running_overlap_ns ||
            q.lateness_minus_ready_ns !== c.application_deadline_lateness_ns - q.removed_observed_ready_ns ||
            q.lateness_minus_clock_ist_overlap_ns !== c.application_deadline_lateness_ns - q.removed_clock_ist_overlap_ns ||
            q.still_missed_minus_ready !== (q.lateness_minus_ready_ns > 0) ||
            q.still_missed_minus_clock_ist_overlap !==
              (q.lateness_minus_clock_ist_overlap_ns > 0)) {
          throw new Error("Deadline sensitivity arithmetic is inconsistent.");
        }
      }
    });
    return d;
  }

  function duration(ns) {
    return (ns / 1e6).toFixed(3) + " ms";
  }
  function preciseDuration(ns) {
    return Math.abs(ns) < 100000
      ? (ns / 1000).toFixed(2) + " µs"
      : duration(ns);
  }
  function filterCycles(rows, query, missesOnly) {
    const q = String(query || "").trim().toLowerCase();
    return rows.filter((row) => {
      if (missesOnly && !row.application_missed_deadline) return false;
      if (!q) return true;
      return [String(row.cycle), "0x" + row.server_rcvid.toString(16),
        String(row.server_rcvid), String(row.send_source_line),
        String(row.receive_source_line), String(row.reply_source_line)]
        .some((value) => value.includes(q));
    });
  }
  function stats(d) {
    const misses = d.cycles.filter((row) => row.application_missed_deadline).length;
    return {count:d.cycles.length, misses, percent: 100 * misses / d.cycles.length};
  }
  function node(tag, className, text) {
    const element = document.createElement(tag);
    if (className) element.className = className;
    if (text !== undefined) element.textContent = String(text);
    return element;
  }
  function get(id) { return document.getElementById(id); }
  function detail(row, d) {
    const target = get("detail");
    target.replaceChildren();
    const table = node("dl");
    const entries = [
      ["Application cycle", row.cycle],
      ["Server PID", d.server_pid],
      ["Message rcvid", "0x" + row.server_rcvid.toString(16)],
      ["Deadline result", row.application_missed_deadline ? "MISSED" : "Met"],
      ["Signed lateness", duration(row.application_deadline_lateness_ns)],
      ["Kernel send→reply entry", duration(row.kernel_send_to_reply_entry_ns)],
      ["Duration difference", duration(row.duration_disagreement_ns)],
      ["Send source line", row.send_source_line],
      ["Receive source line", row.receive_source_line],
      ["Reply-call source line", row.reply_source_line],
      ["Send kernel cycles", row.send_ticks],
      ["Reply-call kernel cycles", row.reply_entry_ticks]
    ];
    entries.forEach(([label, value]) => {
      const box = node("div");
      box.append(node("dt", "", label), node("dd", "", value));
      table.append(box);
    });
    target.append(table);
    const a = row.server_activity;
    if (row.scheduler_state_confidence) {
      const confidence = row.scheduler_state_confidence;
      target.append(node("p", "muted", "Scheduler-state confidence: " +
        confidence.status.replaceAll("_", " ") +
        (confidence.unavailable_reason ? " · " + confidence.unavailable_reason : "") +
        ". Observed thread states do not establish a causal explanation."));
    }
    if (a) {
      target.append(node("h3", "activity-title", "Observed QNX server thread activity"));
      const summary = node("p", "muted",
        "TID " + a.thread_tid + " · RUNNING " + preciseDuration(a.running_ns) +
        " · READY " + preciseDuration(a.ready_ns) +
        " · BLOCKED " + preciseDuration(a.blocked_ns) +
        " · UNOBSERVED " + preciseDuration(a.unobserved_ns));
      target.append(summary);
      const track = node("div", "state-track");
      const total = Math.max(1, a.reception_to_reply_entry_ticks);
      for (const interval of a.intervals) {
        const part = node("span", "state-" + interval.state);
        part.style.width = (100 * (interval.to_ticks - interval.from_ticks) / total).toFixed(4) + "%";
        part.title = interval.state.toUpperCase() +
          " · " + (interval.state_transition_source_line == null
            ? "state not observed" : "source line " + interval.state_transition_source_line);
        track.append(part);
      }
      target.append(track);
      const evidence = node("div", "state-evidence");
      for (const interval of a.intervals.slice(0, 60)) {
        const from = interval.state_transition_source_line == null
          ? "unobserved origin" : "trace line " + interval.state_transition_source_line;
        evidence.append(node("p", "", interval.state.toUpperCase() +
          " · " + preciseDuration(
            (interval.to_ticks - interval.from_ticks) * 1e9 / d.kernel_clock_hz
          ) + " · " + from + (interval.event ? " (" + interval.event + ")" : "")));
      }
      target.append(evidence);

      if (Array.isArray(a.ready_context) && a.ready_context.length) {
        target.append(node("h3", "activity-title", "READY context: observed CPU events"));
        target.append(node("p", "muted",
          "These events occurred in the same READY interval. They establish neither preemption by a higher-priority thread nor an interrupt-driven root cause."));
        for (const context of a.ready_context.slice(0, 50)) {
          const cpu = context.candidate_cpu === null ? "unverified CPU" : "CPU " + context.candidate_cpu;
          target.append(node("p", "", "READY · " + cpu + " · " +
            context.classification.replaceAll("_", " ") +
            " · " + context.peer_running_event_count + " peer RUNNING events" +
            " · " + context.interrupt_event_count + " interrupt events inside READY" +
            " · " + context.preceding_interrupt_event_count + " deliveries/interrupts in the preceding 10 µs" +
            (context.clock_ist_running_overlap_ticks != null ?
              " · clock IST bounded overlap " + preciseDuration(
                context.clock_ist_running_overlap_ticks * 1e9 / d.kernel_clock_hz) : "") +
            " · from trace line " + (context.state_transition_source_line ?? "unknown")));
          for (const event of [...context.peer_running_events, ...context.interrupt_events,
              ...context.preceding_interrupt_events].slice(0, 12)) {
            const thread = event.pid == null ? "" : " PID " + event.pid + " TID " + event.tid;
            target.append(node("p", "muted", "↳ " + event.class + " " + event.name +
              thread + " · trace line " + event.source_line + " · tick " + event.clock_ticks));
          }
          if (Array.isArray(context.clock_ist_running_intervals)) {
            for (const clip of context.clock_ist_running_intervals) {
              target.append(node("p", "muted", "↳ " + clip.name + " PID " +
                clip.pid + " TID " + clip.tid + " · RUNNING line " +
                clip.run_source_line + " → thread-state line " + clip.end_source_line));
            }
          }
          if (context.truncated) target.append(node("p", "muted", "Additional events omitted from display/export; totals preserved."));
        }
      }
      if (a.clock_ist_running_overlap_ns != null) {
        target.append(node("p", "muted", "Clock IST RUNNING overlap: " +
          preciseDuration(a.clock_ist_running_overlap_ns) +
          ". Bounded scheduler-state intersection, not proof of an IRQ's causal latency."));
      }
      target.append(node("p", "muted", a.complete_state_coverage
        ? "Observed kernel state transitions span this server processing window."
        : "WARNING: incomplete state history; missing intervals have not been classified as CPU execution."));
    } else {
      target.append(node("p", "muted", "Server scheduler state attribution is unavailable for this exchange."));
    }
    if (row.deadline_sensitivity) {
      const q = row.deadline_sensitivity;
      target.append(node("h3", "activity-title", "Deadline sensitivity · arithmetic only"));
      target.append(node("p", "", "Subtracting all observed READY: " +
        preciseDuration(q.lateness_minus_ready_ns) +
        (q.still_missed_minus_ready ? " · deadline still missed" : " · deadline met in arithmetic model")));
      target.append(node("p", "", "Subtracting bounded clock IST overlap: " +
        preciseDuration(q.lateness_minus_clock_ist_overlap_ns) +
        (q.still_missed_minus_clock_ist_overlap ? " · deadline still missed" : " · deadline met in arithmetic model")));
      target.append(node("p", "muted", "Not a scheduling replay or causal counterfactual; all other measured durations were held fixed."));
    }
    target.append(node("p", "muted",
      d.instrumented_cycle_identity ?
        "The cycle-to-kernel identity was supported by explicit ClockCycles brackets. Delivery and root cause are not proven." :
        "This cycle correspondence was inferred from a complete, ordered run. It is a candidate, not independent proof of identity."));
  }
  function chart(d) {
    const target = get("chart");
    target.replaceChildren();
    const max = Math.max(d.declared_relative_deadline_ns,
      ...d.cycles.map((row) => Math.max(0, row.application_start_lag_ns + row.application_execution_ns)));
    d.cycles.slice(0, 150).forEach((row) => {
      const group = node("div", "chart-row" + (row.application_missed_deadline ? " miss" : ""));
      const label = node("label", "", "#" + row.cycle);
      const track = node("div", "track");
      const lag = node("span", "lag");
      const exec = node("span", "exec");
      const marker = node("i", "deadline");
      const positiveLag = Math.max(0, row.application_start_lag_ns);
      const lagWidth = 100 * positiveLag / max;
      const execWidth = 100 * row.application_execution_ns / max;
      lag.style.width = Math.min(lagWidth, 100).toFixed(3) + "%";
      exec.style.width = Math.min(execWidth, Math.max(0, 100 - lagWidth)).toFixed(3) + "%";
      marker.style.left = Math.min(100, 100 * d.declared_relative_deadline_ns / max).toFixed(3) + "%";
      track.append(lag, exec, marker);
      const value = node("small", "", duration(row.application_start_lag_ns + row.application_execution_ns));
      group.append(label, track, value);
      target.append(group);
    });
  }
  function render(d) {
    get("dashboard").hidden = false;
    get("status").textContent = d.instrumented_cycle_identity ?
      "CLOCKCYCLES-BRACKETED IDENTITY" : "UNVERIFIED SEQUENCE CANDIDATE";
    get("status").className = "status" + (d.instrumented_cycle_identity ? "" : " candidate");
    const conf = get("confidence");
    conf.className = "notice" + (d.instrumented_cycle_identity ? "" : " warning");
    const quality = d.trace_quality;
    const captureNote = !quality ? " Capture quality metadata absent (legacy export): buffer continuity unknown."
      : quality.status === "limited"
        ? " Capture quality LIMITED: missing buffer-control records or partial IPC evidence; see trace-quality report."
        : " No defects detected in sampled trace controls; capture boundaries still unverified.";
    conf.textContent = (d.instrumented_cycle_identity ?
      "ClockCycles brackets support the cycle-to-kernel exchange identity. This does not demonstrate reply delivery or the cause of a missed deadline." :
      "Candidate only: exchange order, timing offsets and duration agreement are consistent, but there is no independent cycle identity marker. Do not report individual kernel-event attribution as established fact.") + captureNote;
    const s = stats(d);
    get("total").textContent = s.count;
    get("misses").textContent = s.misses + " / " + s.count;
    get("deadline").textContent = duration(d.declared_relative_deadline_ns);
    get("disagreement").textContent = duration(d.max_duration_disagreement_ns);
    chart(d);

    const search = get("search");
    const only = get("missed-only");
    const tbody = get("rows");
    function update() {
      const rows = filterCycles(d.cycles, search.value, only.checked);
      get("count").textContent = rows.length + " matching";
      tbody.replaceChildren();
      rows.slice(0, 500).forEach((row) => {
        const tr = node("tr");
        const values = [
          row.cycle, row.application_missed_deadline ? "MISSED" : "Met",
          duration(row.application_start_lag_ns),
          duration(row.application_execution_ns),
          duration(row.kernel_send_to_reply_entry_ns),
          row.server_activity ? preciseDuration(row.server_activity.running_ns) : "—",
          row.server_activity ? preciseDuration(row.server_activity.ready_ns) : "—",
          duration(row.duration_disagreement_ns),
          [row.send_source_line, row.receive_source_line, row.reply_source_line].join(" → ")
        ];
        values.forEach((value, i) => tr.append(node("td",
          i === 1 ? (row.application_missed_deadline ? "bad" : "good") : "", value)));
        tr.tabIndex = 0;
        tr.setAttribute("role", "button");
        const open = () => {
          tbody.querySelectorAll("tr.selected").forEach((r) => r.classList.remove("selected"));
          tr.classList.add("selected");
          detail(row, d);
        };
        tr.addEventListener("click", open);
        tr.addEventListener("keydown", (event) => {
          if (event.key === "Enter" || event.key === " ") {
            event.preventDefault();
            open();
          }
        });
        tbody.append(tr);
      });
    }
    get("detail").replaceChildren(node("p", "muted", "Select a cycle to inspect its source evidence."));
    search.value = "";
    only.checked = false;
    search.oninput = update;
    only.onchange = update;
    update();
  }
  function init() {
    get("file").addEventListener("change", async (event) => {
      get("error").className = "error";
      get("dashboard").hidden = true;
      const file = event.target.files && event.target.files[0];
      if (!file) return;
      try {
        if (file.size > 32 * 1024 * 1024) throw new Error("File is larger than 32 MB.");
        const parsed = validateAssociation(JSON.parse(await file.text()));
        get("file-label").textContent = file.name + " · server " + parsed.server_pid;
        render(parsed);
      } catch (error) {
        const msg = get("error");
        msg.textContent = "Unable to load the cycle evidence: " + error.message;
        msg.className = "error show";
      }
    });
  }

  const publicApi = {validateAssociation, filterCycles, stats, duration, preciseDuration};
  if (typeof module !== "undefined" && module.exports) {
    module.exports = publicApi;
  }
  // Shared local-only validator for before/after inspection.  Do not
  // initialize the single-run view on another page without its input.
  if (typeof window !== "undefined") window.DeadlineCycleViewer = publicApi;
  if (typeof document !== "undefined" && document.getElementById("file")) {
    init();
    const sample=typeof window!=="undefined" ? window.DeadlineDemoSamples?.baseline : null;
    if(sample) {
      try {
        const run=validateAssociation(sample);
        get("file-label").textContent="QNX sample · baseline · "+run.cycles.length+" cycles";
        render(run);
      } catch(e) {
        get("error").textContent="Sample loading failed: "+e.message;
        get("error").className="error show";
      }
    }
  }
})();