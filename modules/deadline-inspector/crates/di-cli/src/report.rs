//! Self-contained, offline HTML report for a controlled deadline experiment.
//! Only validated numerical measurements are interpolated; no raw trace text
//! or untrusted filenames are embedded into the document.
use di_diagnostics::comparison::DeadlineComparison;
use std::fmt::Write as _;

pub fn render_comparison_html(comparison: &DeadlineComparison) -> String {
    let a = &comparison.baseline;
    let b = &comparison.degraded;
    let baseline_rate = 100.0 * a.misses as f64 / a.samples as f64;
    let degraded_rate = 100.0 * b.misses as f64 / b.samples as f64;

    let mut html = String::from(
        r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Deadline Inspector | Experiment comparison</title>
<style>
:root{font-family:system-ui,-apple-system,Segoe UI,Roboto,sans-serif;color:#18232c;background:#f6f8fb}
*{box-sizing:border-box}body{margin:0}main{max-width:980px;margin:auto;padding:28px 22px 64px}
header{padding:42px 32px;background:#142235;color:white;border-radius:18px;margin-bottom:24px}
.eyebrow{font-size:12px;text-transform:uppercase;letter-spacing:.12em;color:#9fbace;font-weight:700}
h1{font-size:clamp(26px,4vw,40px);margin:14px 0 8px}header p{color:#c3d2dd;max-width:660px;line-height:1.55}
h2{font-size:21px;margin:0 0 16px}.cards{display:grid;grid-template-columns:repeat(auto-fit,minmax(220px,1fr));gap:16px;margin-bottom:24px}
.card,.section{background:white;border-radius:14px;padding:22px;border:1px solid #e0e7ee}
.card small{display:block;color:#5e6c7b;font-size:13px;margin-bottom:8px}.big{font-size:36px;font-weight:800;letter-spacing:-.03em}
.normal{color:#08755a}.degraded{color:#ba452a}
.section{margin-bottom:22px;overflow-x:auto}
table{width:100%;border-collapse:collapse;font-size:14px}th,td{text-align:right;padding:13px 10px;border-bottom:1px solid #e5ebf0}
th:first-child,td:first-child{text-align:left}thead{background:#f3f6f9}
.barrow{margin:14px 0}.barhead{display:flex;justify-content:space-between;font-size:14px;margin-bottom:6px}
.track{height:16px;background:#eaf0f3;border-radius:99px;overflow:hidden}
.fill{height:100%;border-radius:99px}.base{background:#08755a}.slow{background:#ba452a}
.note{border-left:4px solid #6684a0;background:#eef4f9;padding:16px 18px;line-height:1.55;border-radius:4px}
footer{font-size:12px;line-height:1.6;color:#607080;margin-top:24px}
@media print{body{background:white}main{padding:0}.card,.section{break-inside:avoid}}
</style>
</head><body><main>
<header><div class="eyebrow">Deadline Inspector for QNX · Offline evidence report</div>
<h1>Application deadline experiment</h1>
<p>Two independent QNX timing runs, compared using a consistent, validated application-defined deadline. Observational findings, not a formal real-time certification.</p></header>
"#,
    );

    html.push_str(r#"<section class="cards">"#);
    write!(
        &mut html,
        r#"<div class="card"><small>Baseline missed deadlines</small><div class="big normal">{}/{}</div><small>{:.1}% of cycles</small></div>"#,
        a.misses, a.samples, baseline_rate
    )
    .expect("write to String");
    write!(
        &mut html,
        r#"<div class="card"><small>Degraded missed deadlines</small><div class="big degraded">{}/{}</div><small>{:.1}% of cycles</small></div>"#,
        b.misses, b.samples, degraded_rate
    )
    .expect("write to String");
    write!(
        &mut html,
        r#"<div class="card"><small>Mean synchronous duration shift</small><div class="big">{:+.3} ms</div><small>Degraded minus baseline</small></div>"#,
        comparison.mean_execution_delta_ms
    )
    .expect("write to String");
    html.push_str("</section>");

    html.push_str(r#"<section class="section"><h2>Missed-deadline rate</h2>"#);
    write!(
        &mut html,
        r#"<div class="barrow"><div class="barhead"><span>Baseline</span><strong>{baseline_rate:.1}%</strong></div><div class="track"><div class="fill base" style="width:{baseline_rate:.2}%"></div></div></div>"#
    )
    .expect("write to String");
    write!(
        &mut html,
        r#"<div class="barrow"><div class="barhead"><span>Degraded</span><strong>{degraded_rate:.1}%</strong></div><div class="track"><div class="fill slow" style="width:{degraded_rate:.2}%"></div></div></div>"#
    )
    .expect("write to String");
    html.push_str("</section>");

    html.push_str(r#"<section class="section"><h2>Measured timing</h2><table><thead><tr><th>Metric</th><th>Baseline</th><th>Degraded</th></tr></thead><tbody>"#);
    write!(
        &mut html,
        r#"<tr><td>Declared relative deadline</td><td colspan="2">{:.3} ms</td></tr>"#,
        comparison.declared_deadline_ns as f64 / 1e6
    )
    .expect("write to String");
    write!(
        &mut html,
        r#"<tr><td>Cycles</td><td>{}</td><td>{}</td></tr>         <tr><td>Mean synchronous call</td><td>{:.4} ms</td><td>{:.4} ms</td></tr>         <tr><td>P95 synchronous call</td><td>{:.4} ms</td><td>{:.4} ms</td></tr>         <tr><td>Max synchronous call</td><td>{:.4} ms</td><td>{:.4} ms</td></tr>         <tr><td>Mean wakeup lag</td><td>{:.4} ms</td><td>{:.4} ms</td></tr>         <tr><td>Worst signed deadline lateness</td><td>{:.4} ms</td><td>{:.4} ms</td></tr>"#,
        a.samples, b.samples,
        a.execution.mean_ns / 1e6,
        b.execution.mean_ns / 1e6,
        a.execution.p95_ns as f64 / 1e6,
        b.execution.p95_ns as f64 / 1e6,
        a.execution.max_ns as f64 / 1e6,
        b.execution.max_ns as f64 / 1e6,
        a.start_lag.mean_ns / 1e6,
        b.start_lag.mean_ns / 1e6,
        a.worst_lateness_ns as f64 / 1e6,
        b.worst_lateness_ns as f64 / 1e6,
    )
    .expect("write to String");
    html.push_str("</tbody></table></section>");

    html.push_str(
        r#"<section class="section"><h2>Interpretation and limitations</h2>
<p class="note">A change in the observed deadline-miss rate and synchronous-call duration is demonstrated by the application measurements. Attribution to particular kernel events, reply-wait intervals or scheduler behavior requires separately identified kernel traces and an explicit clock-alignment method.</p>
<p>All timing values represent the observed sample. A measured maximum is <strong>not</strong> a proven worst-case execution time (WCET). QEMU/KVM is not a hard real-time certification platform.</p></section>
<footer>Generated offline by Deadline Inspector for QNX. No network requests, telemetry or external assets.</footer>
</main></body></html>"#,
    );
    html
}

#[cfg(test)]
mod tests {
    use super::*;
    use di_diagnostics::{comparison::compare_deadlines, parse_deadline_csv};

    #[test]
    fn report_is_standalone_and_faithful_to_sample_counts() {
        let base = parse_deadline_csv(
            include_str!("../../../fixtures/measurements/ipc-baseline.synthetic.csv").as_bytes(),
        ).unwrap().unwrap();
        let degraded = parse_deadline_csv(
            include_str!("../../../fixtures/measurements/ipc-degraded.synthetic.csv").as_bytes(),
        ).unwrap().unwrap();
        let comparison = compare_deadlines(&base, &degraded).unwrap();
        let html = render_comparison_html(&comparison);
        assert!(html.contains("0/2"));
        assert!(html.contains("2/2"));
        assert!(html.contains("+3.000 ms"));
        assert!(html.contains("not</strong> a proven worst-case"));
        assert!(!html.contains("<script"));
        assert!(!html.contains("https://"));
    }
}
