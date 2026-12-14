import { PrivateError } from './presentation'
import type { GraphSnapshot, Relation } from './types'
import type { Translate } from './industrial'
import { annotation, ms, type Timing } from './timing'
import { download } from './download'
import { analyzeChain, chainFixture } from './chain-analysis.mjs'
const samples = ['baseline', 'late'].map((mode) => analyzeChain(chainFixture(mode)))
export default function ChainTiming({
  graph,
  t,
  declared,
  timing,
  locate,
}: {
  graph: GraphSnapshot | null
  declared: Relation[]
  t: Translate
  timing: Timing
  locate: (id: string) => void
}) {
  const { trace, load, busy, error } = timing,
    report = trace?.report
  const reasons: Record<string, string> = {
    'missing or invalid trace metadata': 'métadonnées absentes ou invalides',
    'correlation or clock domain mismatch': 'corrélation ou domaine d’horloge incompatible',
    'missing or non-monotonic timestamps': 'horodatages absents ou incohérents',
  }
  return (
    <section id="chain-timing">
      <h3>{t('End-to-end timing', 'Délais de bout en bout')}</h3>
      <p>
        {t(
          'Experimental event flow. ID matches only. The first observed delay does not prove causality.',
          'Flux événementiel expérimental. Association par identifiant uniquement. Le premier retard observé ne prouve aucune causalité.',
        )}
      </p>
      <div className="editor-row">
        {['baseline', 'late', 'unknown', 'clock'].map((m, i) => (
          <button key={m} aria-pressed={trace?.sample === m} onClick={() => void load(m)}>
            {
              [
                t('Synthetic reference', 'Référence synthétique'),
                t('Synthetic sensor delay', 'Retard capteur synthétique'),
                t('Missing correlation', 'Corrélation manquante'),
                t('Different clocks', 'Horloges différentes'),
              ][i]
            }
          </button>
        ))}
      </div>
      <label>
        {t('Import application trace', 'Importer une trace applicative')}{' '}
        <input
          type="file"
          accept=".json,application/json"
          onChange={(e) => {
            const f = e.target.files?.[0]
            e.target.value = ''
            if (f) void load(f)
          }}
        />
      </label>
      {busy && (
        <p role="status">
          {t('Analyzing…', 'Analyse…')} {timing.pending}
        </p>
      )}
      {error && <PrivateError message={t('Trace rejected', 'Trace rejetée') + ' · ' + error} t={t} />}
      {trace && report && (
        <>
          <p>
            {trace.imported
              ? t('Imported · reported origin', 'Importé · origine déclarée')
              : t('Generated', 'Généré')}{' '}
            · <code>{trace.label}</code>
          </p>
          <p role="status" className={'verdict ' + report.status}>
            {report.status === 'indeterminate'
              ? t('Indeterminate', 'Indéterminé') +
                ' — ' +
                t(report.reason!, reasons[report.reason!] ?? report.reason!)
              : report.origin +
                ' · ' +
                (report.status === 'pass'
                  ? t('Global deadline met', 'Échéance globale respectée')
                  : t('Global deadline missed', 'Échéance globale dépassée')) +
                ' · ' +
                ms(report.global_ns!) +
                ' / ' +
                ms(report.global_budget_ns!)}
          </p>
          <div className="stage-grid">
            {report.stages.map((s, i) => {
              const node = graph?.nodes.find((n) => n.node_id === s.node_id)
              return (
                <article
                  key={s.node_id}
                  className={'stage ' + (s.local_status === 'late' || s.publication_late ? 'miss' : 'pass')}
                >
                  <strong>
                    {i + 1} ·{' '}
                    {node?.label ??
                      [
                        t('Sensor', 'Capteur'),
                        t('Controller', 'Contrôleur'),
                        t('Simulated actuator', 'Actionneur simulé'),
                      ][i]}
                  </strong>
                  <p>
                    <code>{s.node_id}</code> ·{' '}
                    {node
                      ? t('inventory match', 'présent dans l’inventaire')
                      : t('lab trace node', 'nœud de trace laboratoire')}
                  </p>
                  <strong>{annotation(trace, s.node_id, t)}</strong>
                  <p>
                    {t('Local', 'Local')} · {ms(s.local_ns)} / {ms(s.budget_ns)}
                    {s.publication_ns !== null &&
                      ' · ' + t('Publication', 'Publication') + ' ' + ms(s.publication_ns)}
                  </p>
                  {i > 0 && (
                    <p>
                      → {t('Handoff', 'Transfert')} {ms(s.transfer_or_release_ns)} ·{' '}
                      {declared.some(
                        (e) =>
                          e.source_id === s.node_id &&
                          e.target_id === report.stages[i - 1].node_id &&
                          e.kind === 'declared_dependency',
                      )
                        ? t('matches declared dependency', 'dépendance déclarée correspondante')
                        : t('experiment edge only', 'liaison de l’expérience uniquement')}
                    </p>
                  )}
                  {report.first_observed_delay === s.node_id && (
                    <p>{t('FIRST OBSERVED DELAY', 'PREMIER RETARD OBSERVÉ')}</p>
                  )}
                  {s.downstream_global_miss && (
                    <p>
                      {t(
                        'Downstream of observed delay · global miss',
                        'En aval du retard observé · échéance globale dépassée',
                      )}
                    </p>
                  )}
                  {node && (
                    <button
                      onClick={() => {
                        if (timing.project(trace, s.node_id)) locate(s.node_id)
                      }}
                    >
                      {t('Show on map', 'Voir sur la carte')}
                    </button>
                  )}
                </article>
              )
            })}
          </div>
          {report.status === 'indeterminate' &&
            trace.ids.map(
              (id, i) =>
                graph?.nodes.some((n) => n.node_id === id) && (
                  <button
                    key={i}
                    onClick={() => {
                      if (timing.project(trace, id)) locate(id)
                    }}
                  >
                    {t('Show on map', 'Voir sur la carte')} · {id}
                  </button>
                ),
            )}
          <p>
            <code>
              {t('Trace bytes', 'Octets de la trace')} SHA-256 · {trace.digest}
            </code>
          </p>
          <button onClick={() => download('aegis-chain-trace.json', trace.bytes)}>
            {t('Export application trace', 'Exporter la trace applicative')}
          </button>
          <button
            onClick={() =>
              download(
                'aegis-chain-report.json',
                JSON.stringify({ ...report, source_trace_sha256: trace.digest }, null, 2),
              )
            }
          >
            {t('Export timing report', 'Exporter le rapport temporel')}
          </button>
        </>
      )}
      <h4>{t('Synthetic comparison', 'Comparaison synthétique')}</h4>
      {samples.map((s) => (
        <p key={s.status}>
          {s.status.toUpperCase()} ·{' '}
          <meter min={0} max={Math.max(...samples.map((v) => v.global_ns!))} value={s.global_ns!} />{' '}
          {ms(s.global_ns!)} / {ms(s.global_budget_ns!)}
        </p>
      ))}
    </section>
  )
}
