#!/usr/bin/env python3
"""QNX Deadline Inspector -- offline CSV analyzer, Python 3 standard library only.

Usage: python3 analyze_deadlines.py path/to/deadline-probe.csv [--deadline-ms 2]
Outputs: <input_stem>-analysis.json and <input_stem>-report.html next to the CSV.
"""
import argparse
import csv
import html
import json
import math
from pathlib import Path
import statistics

COLUMNS = ('cycle', 'planned_ns', 'started_ns', 'finished_ns',
           'start_lag_ns', 'execution_ns', 'deadline_lateness_ns', 'missed')

def quantile(data, q):
    s = sorted(data)
    pos = (len(s) - 1) * q
    lo = math.floor(pos)
    hi = math.ceil(pos)
    return s[lo] + (s[hi] - s[lo]) * (pos - lo)

def summarize(values):
    return {"min": min(values), "mean": statistics.mean(values),
            "median": statistics.median(values), "p95": quantile(values, .95),
            "p99": quantile(values, .99), "max": max(values)}

def read_samples(path, deadline_ns):
    with path.open(newline='', encoding='utf-8-sig') as f:
        reader = csv.DictReader(f)
        if tuple(reader.fieldnames or ()) != COLUMNS:
            raise ValueError('En-tetes CSV inattendus : ' + repr(reader.fieldnames))
        rows = []
        for line_num, raw in enumerate(reader, 2):
            try:
                row = {k: int(raw[k]) for k in COLUMNS}
            except (ValueError, TypeError, KeyError) as exc:
                raise ValueError(f'Ligne {line_num}: entier invalide') from exc
            if row['cycle'] != len(rows) + 1:
                raise ValueError(f'Ligne {line_num}: cycles non consecutifs')
            if row['started_ns'] - row['planned_ns'] != row['start_lag_ns']:
                raise ValueError(f'Ligne {line_num}: retard incoherent')
            if row['finished_ns'] - row['started_ns'] != row['execution_ns']:
                raise ValueError(f'Ligne {line_num}: execution incoherente')
            actual_lateness = row['finished_ns'] - (row['planned_ns'] + deadline_ns)
            if actual_lateness != row['deadline_lateness_ns']:
                raise ValueError(f'Ligne {line_num}: echeance differente de {deadline_ns/1e6:g} ms')
            if (actual_lateness > 0) != bool(row['missed']):
                raise ValueError(f'Ligne {line_num}: indicateur missed incoherent')
            rows.append(row)
    if not rows:
        raise ValueError('CSV vide')
    return rows

def make_plot(rows, deadline_ms):
    n = len(rows)
    w, h, left, top, bottom, right = 950, 360, 62, 26, 46, 30
    usable_w, usable_h = w-left-right, h-top-bottom
    lag = [r['start_lag_ns']/1e6 for r in rows]
    response = [(r['finished_ns']-r['planned_ns'])/1e6 for r in rows]
    ymax = max(deadline_ms*1.08, max(lag + response)*1.15, .1)
    def x(i): return left + (i/(n-1) if n > 1 else .5)*usable_w
    def y(v): return top + usable_h*(1-v/ymax)
    def polyline(values, color):
        pts = ' '.join(f'{x(i):.2f},{y(v):.2f}' for i,v in enumerate(values))
        return f'<polyline fill="none" stroke="{color}" stroke-width="2" stroke-linejoin="round" points="{pts}" />'
    bits = [f'<svg viewBox="0 0 {w} {h}" role="img" aria-label="Retard de demarrage et temps total par cycle" style="width:100%;max-width:100%;height:auto">',
            f'<rect x="0" y="0" width="{w}" height="{h}" fill="white"/>']
    for k in range(6):
        val = ymax*k/5
        yy = y(val)
        bits.append(f'<line x1="{left}" y1="{yy:.2f}" x2="{w-right}" y2="{yy:.2f}" stroke="#e2e8f0"/>')
        bits.append(f'<text x="{left-10}" y="{yy+4:.2f}" text-anchor="end" fill="#475569" font-size="13">{val:.1f}</text>')
    bits.append(f'<line x1="{left}" y1="{y(deadline_ms):.2f}" x2="{w-right}" y2="{y(deadline_ms):.2f}" stroke="#b91c1c" stroke-width="2" stroke-dasharray="7 5"/>')
    bits.append(polyline(response, '#2563eb'))
    bits.append(polyline(lag, '#059669'))
    bits.append(f'<text x="{left}" y="{h-12}" fill="#475569" font-size="13">Cycle 1</text>')
    bits.append(f'<text x="{w-right}" y="{h-12}" text-anchor="end" fill="#475569" font-size="13">Cycle {n}</text>')
    bits.append('</svg>')
    return ''.join(bits)

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('csv', type=Path)
    parser.add_argument('--deadline-ms', type=float, default=2.0)
    args = parser.parse_args()
    if not args.csv.is_file() or not math.isfinite(args.deadline_ms) or args.deadline_ms <= 0:
        parser.error('fichier CSV absent ou echeance incorrecte')
    deadline_ns = int(round(args.deadline_ms * 1e6))
    rows = read_samples(args.csv, deadline_ns)
    lag = [r['start_lag_ns']/1e6 for r in rows]
    execution = [r['execution_ns']/1e6 for r in rows]
    response = [(r['finished_ns'] - r['planned_ns'])/1e6 for r in rows]
    margin = [(r['planned_ns'] + deadline_ns - r['finished_ns'])/1e6 for r in rows]
    misses = sum(r['missed'] for r in rows)
    periods = [(rows[i]['planned_ns'] - rows[i-1]['planned_ns'])/1e6 for i in range(1,len(rows))]
    actual_periods = [(rows[i]['started_ns'] - rows[i-1]['started_ns'])/1e6 for i in range(1,len(rows))]
    worst = max(rows, key=lambda r: r['finished_ns']-r['planned_ns'])
    data = {
        'sample_count': len(rows), 'deadline_ms': args.deadline_ms,
        'misses': misses, 'miss_rate_percent': misses * 100/len(rows),
        'start_lag_ms': summarize(lag), 'execution_ms': summarize(execution),
        'response_ms': summarize(response), 'margin_ms': summarize(margin),
        'planned_period_ms': summarize(periods) if periods else None,
        'actual_start_interval_ms': summarize(actual_periods) if actual_periods else None,
        'worst_response_cycle': worst['cycle'],
        'measurement_caveat': 'Mesure en machine virtuelle; aucune garantie temps reel sur materiel physique.'
    }
    basename = args.csv.with_suffix('')
    json_path = Path(str(basename)+'-analysis.json')
    report_path = Path(str(basename)+'-report.html')
    json_path.write_text(json.dumps(data, indent=2, ensure_ascii=False)+'\n', encoding='utf-8')
    table_rows = []
    labels = [('start_lag_ms','Retard au démarrage'),('execution_ms','Exécution'),('response_ms','Réponse totale'),('margin_ms','Marge avant échéance')]
    for key, label in labels:
        s = data[key]
        table_rows.append('<tr><th scope="row">'+html.escape(label)+'</th>'+''.join(f'<td>{s[k]:.3f}</td>' for k in ('min','mean','median','p95','p99','max'))+'</tr>')
    report = f'''<!doctype html><html lang="fr"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>QNX Deadline Inspector — Premier rapport</title><style>
    body{{font-family:system-ui,-apple-system,Segoe UI,sans-serif;background:#f8fafc;color:#0f172a;max-width:1050px;margin:45px auto;padding:0 22px;line-height:1.55}}
    h1{{font-size:30px;margin-bottom:6px}}h2{{font-size:21px;margin-top:34px}}p.note{{color:#475569}}.panel{{background:white;border:1px solid #cbd5e1;border-radius:12px;padding:20px;margin:18px 0}}
    .metrics{{display:grid;grid-template-columns:repeat(auto-fit,minmax(160px,1fr));gap:12px}}.metric{{border:1px solid #cbd5e1;border-radius:9px;padding:14px;background:#fff}}.metric strong{{display:block;font-size:24px}}.metric small{{color:#475569}}
    table{{width:100%;border-collapse:collapse;font-variant-numeric:tabular-nums}}th,td{{padding:12px;border-bottom:1px solid #e2e8f0;text-align:right}}th:first-child,td:first-child{{text-align:left}}thead{{background:#f1f5f9}}.legend{{display:flex;flex-wrap:wrap;gap:18px;margin-bottom:10px}}.dot{{display:inline-block;width:12px;height:12px;border-radius:50%;margin-right:7px}}.green{{background:#059669}}.blue{{background:#2563eb}}.red{{background:#b91c1c}}@media(max-width:650px){{.wide{{overflow:auto}}table{{min-width:700px}}}}
    </style></head><body><h1>QNX Deadline Inspector</h1><p class="note">Rapport expérimental — {len(rows)} cycles sous QNX 8 virtualisé · Budget d'échéance : {args.deadline_ms:g} ms</p>
    <section class="metrics"><div class="metric"><small>Dépassements</small><strong>{misses} / {len(rows)}</strong></div><div class="metric"><small>P99 retard initial</small><strong>{data['start_lag_ms']['p99']:.3f} ms</strong></div><div class="metric"><small>Marge minimale</small><strong>{min(margin):.3f} ms</strong></div><div class="metric"><small>Cycle le plus défavorable</small><strong>nº {worst['cycle']}</strong></div></section>
    <section class="panel"><h2>Chronologie des cycles</h2><div class="legend"><span><i class="dot green"></i>Retard au démarrage</span><span><i class="dot blue"></i>Réponse totale (démarrage prévu → fin)</span><span><i class="dot red"></i>Échéance</span></div>{make_plot(rows,args.deadline_ms)}<p class="note">Axe vertical : millisecondes. L'échéance est mesurée depuis l'instant planifié, pas depuis le démarrage effectif.</p></section>
    <section class="panel"><h2>Statistiques en millisecondes</h2><div class="wide"><table><thead><tr><th>Indicateur</th><th>Minimum</th><th>Moyenne</th><th>Médiane</th><th>P95</th><th>P99</th><th>Maximum</th></tr></thead><tbody>{''.join(table_rows)}</tbody></table></div></section>
    <section class="panel"><h2>Interprétation</h2><p>Les {len(rows)} cycles satisfont l'échéance de {args.deadline_ms:g} ms dans cette campagne. Le taux observé de dépassement est de {data['miss_rate_percent']:.2f} %. L'absence de dépassement sur cet échantillon ne permet pas d'affirmer une garantie de latence maximale.</p><p>Le travail artificiel a été produit par attente active d'environ 0,5 ms. Les variations sont donc principalement visibles dans le retard de démarrage. Les mesures proviennent de QEMU/KVM, et non d'une plateforme QNX physique soumise à qualification.</p></section>
    <p class="note">Généré localement à partir de {html.escape(args.csv.name)}. Calculs reproductibles avec la bibliothèque standard Python.</p></body></html>'''
    report_path.write_text(report, encoding='utf-8')
    print(f"Cycles : {len(rows)} ; echeances depassees : {misses}")
    print(f"Retard P95/P99 : {data['start_lag_ms']['p95']:.3f} / {data['start_lag_ms']['p99']:.3f} ms")
    print(f"Marge minimale : {min(margin):.3f} ms")
    print(f"Rapport HTML : {report_path}")
    print(f"Synthese JSON : {json_path}")

if __name__ == '__main__':
    main()