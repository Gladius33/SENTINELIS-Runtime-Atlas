(function (root) {
  "use strict";

  const SCHEMA = "deadline-inspector.qnx-ipc-evidence.v1";

  function safeInt(value) {
    return Number.isSafeInteger(value) && value >= 0;
  }

  function requireCount(value, name) {
    if (!safeInt(value)) throw new Error("Invalid " + name + " in evidence file.");
    return value;
  }

  function validateEvidence(data) {
    if (!data || typeof data !== "object" || Array.isArray(data) || data.schema !== SCHEMA) {
      throw new Error("Unsupported evidence schema. Expected " + SCHEMA + ".");
    }
    if (!safeInt(data.server_pid) || data.server_pid === 0) {
      throw new Error("Invalid receiving-server PID.");
    }
    if (!data.outcomes || !data.quality || !data.latency ||
        !Array.isArray(data.reply_calls) || !Array.isArray(data.error_calls) ||
        !Array.isArray(data.pending)) {
      throw new Error("Missing evidence sections.");
    }
    const o = data.outcomes;
    ["verified_reply_calls", "unverified_reply_calls", "error_calls", "pending_chains"]
      .forEach((k) => requireCount(o[k], "outcomes." + k));
    if (o.verified_reply_calls + o.unverified_reply_calls !== data.reply_calls.length ||
        o.error_calls !== data.error_calls.length || o.pending_chains !== data.pending.length) {
      throw new Error("Inconsistent evidence counts.");
    }
    const q = data.quality;
    ["parser_warnings", "ipc_warnings_global", "ambiguous_chains_global",
      "missing_control_buffers"].forEach((k) => requireCount(q[k], "quality." + k));
    const hz = data.kernel_cycles_per_second;
    if (hz !== null && (!safeInt(hz) || hz < 1)) {
      throw new Error("Kernel clock frequency is invalid.");
    }
    data.reply_calls.forEach((c, index) => {
      const required = ["rcvid", "send_ticks", "receive_ticks", "reply_call_ticks",
        "send_to_receive_ticks", "receive_to_reply_call_ticks", "send_to_reply_call_ticks",
        "send_source_line", "receive_source_line", "reply_call_source_line"];
      required.forEach((k) => requireCount(c[k], "reply_calls[" + index + "]." + k));
      if (typeof c.caller_pid_observed !== "boolean" ||
          c.outcome !== "reply_syscall_entry_only" ||
          c.send_ticks > c.receive_ticks || c.receive_ticks > c.reply_call_ticks ||
          c.receive_ticks - c.send_ticks !== c.send_to_receive_ticks ||
          c.reply_call_ticks - c.receive_ticks !== c.receive_to_reply_call_ticks ||
          c.reply_call_ticks - c.send_ticks !== c.send_to_reply_call_ticks) {
        throw new Error("Contradictory reply-call observation at index " + index + ".");
      }
    });
    data.error_calls.forEach((c, index) => {
      ["rcvid", "send_source_line", "receive_source_line", "error_call_source_line"]
        .forEach((k) => requireCount(c[k], "error_calls[" + index + "]." + k));
      if (c.error_code !== null && !safeInt(c.error_code)) {
        throw new Error("Invalid error-code field.");
      }
    });
    data.pending.forEach((c, index) => {
      ["rcvid", "send_source_line"].forEach((k) => requireCount(c[k], "pending[" + index + "]." + k));
      if (c.receive_source_line !== null) requireCount(c.receive_source_line, "pending receive line");
    });
    if (data.application_clock_aligned !== false ||
        data.successful_reply_delivery_confirmed !== false) {
      throw new Error("Unsupported alignment or reply-delivery claim.");
    }
    return data;
  }

  function toMs(ticks, hz) {
    return safeInt(ticks) && safeInt(hz) && hz > 0 ? ticks * 1000 / hz : null;
  }

  function formatDuration(ticks, hz) {
    const ms = toMs(ticks, hz);
    return ms === null ? String(ticks) + " ticks" : ms.toFixed(4) + " ms";
  }

  function el(tag, className, content) {
    const node = document.createElement(tag);
    if (className) node.className = className;
    if (content !== undefined && content !== null) node.textContent = String(content);
    return node;
  }

  function byId(id) { return document.getElementById(id); }

  function showError(message) {
    const node = byId("error");
    node.textContent = message;
    node.classList.add("visible");
  }

  function clearError() {
    const node = byId("error");
    node.classList.remove("visible");
    node.textContent = "";
  }

  function rowsFor(data) {
    return [
      ...data.reply_calls.map((c) => ({
        ...c,
        type: "reply",
        verified: c.caller_pid_observed,
        totalTicks: c.send_to_reply_call_ticks,
        lines: [c.send_source_line, c.receive_source_line, c.reply_call_source_line]
      })),
      ...data.error_calls.map((c) => ({
        ...c, type: "error", verified: false, totalTicks: null,
        lines: [c.send_source_line, c.receive_source_line, c.error_call_source_line]
      })),
      ...data.pending.map((c) => ({
        ...c, type: "pending", verified: false, totalTicks: null,
        lines: [c.send_source_line, c.receive_source_line]
      }))
    ];
  }

  function showDetail(item, hz) {
    const parent = byId("detail");
    parent.replaceChildren();
    const info = el("dl");
    const values = [
      ["Observation", item.type === "reply" ? "Reply syscall entry" :
        item.type === "error" ? "MsgError syscall entry" : "Unresolved chain"],
      ["Scoped rcvid", "0x" + item.rcvid.toString(16)],
      ["Caller PID established", item.verified ? "Yes" : "No / not applicable"],
      ["Send source line", item.send_source_line],
      ["Receive source line", item.receive_source_line],
      ["Terminal-call source line", item.reply_call_source_line ?? item.error_call_source_line ?? "Not observed"],
      ["Kernel send timestamp", item.send_ticks ?? "Not exported"],
      ["Kernel receive timestamp", item.receive_ticks ?? "Not exported"],
      ["Reply syscall entry timestamp", item.reply_call_ticks ?? "Not observed"],
      ["Observed duration", item.totalTicks !== null ? formatDuration(item.totalTicks, hz) : "Unresolved"],
      ["Error code", item.type === "error" ? (item.error_code ?? "Unavailable") : "Not applicable"]
    ];
    values.forEach(([label, value]) => {
      const div = el("div");
      div.append(el("dt", "", label), el("dd", "", value));
      info.append(div);
    });
    parent.append(info);
    parent.append(el("p", "muted", "These line numbers refer to the decoded trace file used for this JSON export. Kernel and application clocks have not been aligned."));
  }

  function renderLatency(data) {
    const host = byId("latency");
    host.replaceChildren();
    const stats = data.latency;
    const rows = [
      ["Send → receive", stats.send_to_receive],
      ["Receive → reply-call entry", stats.receive_to_reply_call],
      ["Send → reply-call entry", stats.send_to_reply_call]
    ];
    const available = rows.filter((r) => r[1] && Number.isFinite(r[1].mean));
    const maxMean = Math.max(1, ...available.map((r) => r[1].mean));
    if (!available.length) {
      host.append(el("p", "muted", "No caller-verified reply observations."));
      return;
    }
    rows.forEach(([name, value]) => {
      if (!value) return;
      const row = el("div", "barrow");
      const header = el("div", "barheader");
      header.append(el("span", "", name),
        el("strong", "", formatDuration(Math.round(value.mean), data.kernel_cycles_per_second)));
      const track = el("div", "track");
      const fill = el("div", "fill");
      fill.style.width = Math.max(0, Math.min(100, value.mean * 100 / maxMean)).toFixed(2) + "%";
      track.append(fill);
      row.append(header, track);
      host.append(row);
    });
  }

  function render(data) {
    byId("dashboard").hidden = false;
    byId("verified").textContent = data.outcomes.verified_reply_calls;
    byId("unverified").textContent = data.outcomes.unverified_reply_calls;
    byId("errors").textContent = data.outcomes.error_calls;
    byId("pending").textContent = data.outcomes.pending_chains;
    const incomplete = !!data.quality.observed_evidence_incomplete;
    const q = byId("quality-status");
    q.textContent = incomplete ? "Evidence limitations detected" : "No reported continuity gaps";
    q.className = "state" + (incomplete ? " issue" : "");
    byId("quality-details").textContent =
      "Server PID " + data.server_pid +
      " · Missing buffers " + data.quality.missing_control_buffers +
      " · Parser warnings " + data.quality.parser_warnings +
      " · Global IPC warnings " + data.quality.ipc_warnings_global;
    byId("clock").textContent = data.kernel_cycles_per_second
      ? "Kernel clock: " + data.kernel_cycles_per_second.toLocaleString() + " ticks/s"
      : "Kernel clock unknown — timing remains in raw ticks";
    renderLatency(data);

    const all = rowsFor(data);
    const search = byId("search");
    const verified = byId("verified-only");
    const tbody = byId("rows");
    const shown = byId("shown");
    const limit = 250;

    function refresh() {
      const query = search.value.trim().toLowerCase();
      const visible = all.filter((item) => {
        if (verified.checked && !item.verified) return false;
        if (!query) return true;
        const searchable = ["0x" + item.rcvid.toString(16), String(item.rcvid),
          ...item.lines.filter((value) => value !== null && value !== undefined).map(String)];
        return searchable.some((value) => value.toLowerCase().includes(query));
      });
      shown.textContent = visible.length + " matching · showing " + Math.min(limit, visible.length);
      tbody.replaceChildren();
      visible.slice(0, limit).forEach((item) => {
        const tr = el("tr");
        const cells = [
          "0x" + item.rcvid.toString(16),
          item.type === "reply" ? (item.verified ? "Observed caller" : "Caller unverified")
            : item.type === "error" ? "MSG_ERROR" : "Unresolved",
          item.type === "reply" ? formatDuration(item.send_to_receive_ticks, data.kernel_cycles_per_second) : "—",
          item.type === "reply" ? formatDuration(item.receive_to_reply_call_ticks, data.kernel_cycles_per_second) : "—",
          item.totalTicks === null ? "—" : formatDuration(item.totalTicks, data.kernel_cycles_per_second),
          item.lines.filter((line) => line != null).join(" / ")
        ];
        cells.forEach((value, index) => {
          tr.append(el("td", index === 5 ? "src" : index === 1 && !item.verified ? "warn" : "", value));
        });
        tr.tabIndex = 0;
        tr.setAttribute("role", "button");
        tr.setAttribute("aria-label", "Inspect rcvid 0x" + item.rcvid.toString(16));
        const select = () => {
          tbody.querySelectorAll("tr.selected").forEach((row) => row.classList.remove("selected"));
          tr.classList.add("selected");
          showDetail(item, data.kernel_cycles_per_second);
        };
        tr.addEventListener("click", select);
        tr.addEventListener("keydown", (event) => {
          if (event.key === "Enter" || event.key === " ") { event.preventDefault(); select(); }
        });
        tbody.append(tr);
      });
    }
    search.oninput = refresh;
    verified.onchange = refresh;
    search.value = "";
    verified.checked = false;
    byId("detail").replaceChildren(el("div", "placeholder", "Select a chain to inspect its source-line evidence."));
    refresh();
  }

  function init() {
    const input = byId("evidence-file");
    input.addEventListener("change", async () => {
      clearError();
      const file = input.files && input.files[0];
      if (!file) return;
      byId("dashboard").hidden = true;
      try {
        if (file.size > 32 * 1024 * 1024) throw new Error("JSON exceeds 32 MB. Export a smaller subset.");
        const raw = await file.text();
        const parsed = validateEvidence(JSON.parse(raw));
        byId("file-name").textContent = file.name + " · server PID " + parsed.server_pid;
        render(parsed);
      } catch (error) {
        showError("Unable to open IPC evidence: " + error.message);
      }
    });
  }

  if (typeof module !== "undefined" && module.exports) {
    module.exports = { validateEvidence, toMs, formatDuration, rowsFor };
  }
  if (typeof document !== "undefined") {
    init();
    const demo=typeof window!=="undefined" ? window.DeadlineDemoSamples?.ipc : null;
    if(demo) {
      try {
        const ipc=validateEvidence(demo);
        byId("file-name").textContent="QNX sample · observed IPC";
        render(ipc);
      } catch(e) {showError("Sample loading failed: "+e.message);}
    }
  }
})(typeof globalThis !== "undefined" ? globalThis : this);