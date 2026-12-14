import { PrivateError } from './presentation'
import { useState } from 'react'
import { topologyRequest } from './TopologyPanel'
type Trace = {
  step: string
  code: number
  now: number
  confirmed: number[]
  reserved: number[]
  effects: number[]
  locked: boolean
}
type Verification = {
  verdict: string
  states: number
  transitions: number
  deepest_discovered: number
  requested_depth: number
  max_effect_total: number
  max_reserved_total: number
  violated: string | null
  counterexample: Trace[]
  scope: string[]
}
type Campaign = {
  mode: string
  passed: number
  total: number
  cases: { id: string; passed: boolean; expected: string; observed: string; trace: Trace[] }[]
}
type Dosing = {
  mode: string
  accepted: number
  denied: number
  shared_budget: number
  protected_total: number
  baseline_total: number
  rows: {
    command: number
    controller: number
    decision: number
    protected_total: number
    baseline_total: number
  }[]
}
type Asset = { id: string; role: string; zone: string; criticality: string; health: string }
type Dependency = { dependent: string; prerequisite: string; required: boolean }
type Model = { schema: string; sector: string; assets: Asset[]; dependencies: Dependency[] }
type Threat = {
  assets: { id: string; health: string; impact: string; causes: string[] }[]
  findings: { asset: string; category: string; scenario: string; control: string; status: string }[]
  boundaries: Dependency[]
  warnings: string[]
}
const demo: Model = {
  schema: 'aegis.threat/v1',
  sector: 'industrial',
  assets: [
    { id: 'sensor_a', role: 'sensor', zone: 'field', criticality: 'high', health: 'compromised' },
    { id: 'controller_a', role: 'controller', zone: 'control', criticality: 'critical', health: 'healthy' },
    { id: 'actuator_a', role: 'actuator', zone: 'field', criticality: 'critical', health: 'healthy' },
    { id: 'controller_b', role: 'controller', zone: 'control', criticality: 'critical', health: 'healthy' },
    { id: 'audit', role: 'service', zone: 'review', criticality: 'medium', health: 'healthy' },
  ],
  dependencies: [
    { dependent: 'controller_a', prerequisite: 'sensor_a', required: true },
    { dependent: 'actuator_a', prerequisite: 'controller_a', required: true },
    { dependent: 'audit', prerequisite: 'controller_a', required: false },
  ],
}
function save(name: string, v: unknown) {
  const u = URL.createObjectURL(new Blob([JSON.stringify(v, null, 2)], { type: 'application/json' }))
  const a = document.createElement('a')
  a.href = u
  a.download = name
  a.click()
  URL.revokeObjectURL(u)
}
import type { Translate } from './industrial'
function DosingPlot({ report: r, t }: { report: Dosing; t: Translate }) {
  const max = Math.max(
    1,
    r.shared_budget,
    ...r.rows.map((row) => Math.max(row.protected_total, row.baseline_total)),
  )
  const x = (i: number) => 36 + (580 * i) / Math.max(1, r.rows.length),
    y = (n: number) => 191 - (161 * n) / max
  return (
    <figure className="plot">
      <figcaption>
        {r.mode} · {t('Shared budget', 'Budget partagé')} {r.shared_budget} ·{' '}
        <span className="factory-net">{t('Mediated', 'Avec médiation')}</span> /{' '}
        <span className="factory-bus">{t('Unmediated', 'Sans médiation')}</span>
      </figcaption>
      <svg role="img" aria-label={t('Cumulative dosing', 'Dosage cumulatif')} viewBox="0 0 655 225">
        <line
          x1="30"
          x2="630"
          y1={y(r.shared_budget)}
          y2={y(r.shared_budget)}
          stroke="#bacddd"
          strokeDasharray="4 4"
        />
        <text x="0" y={y(r.shared_budget)} fill="#bacddd">
          {r.shared_budget}
        </text>
        {(['baseline_total', 'protected_total'] as const).map((field, k) => (
          <polyline
            key={field}
            points={['36,191', ...r.rows.map((v, i) => x(i + 1) + ',' + y(v[field]))].join(' ')}
            fill="none"
            stroke={k ? '#84e4cf' : '#f3c27b'}
            strokeWidth={k ? 3 : 7}
          />
        ))}
        {r.rows.map((v, i) => (
          <g key={v.command} textAnchor="middle">
            <text x={x(i + 1)} y="213" fill="#bacddd">
              {v.command}
            </text>
            <text
              x={x(i + 1)}
              y={y(v.protected_total) + 6}
              fill={v.decision === 0 ? '#84e4cf' : '#ff9b96'}
              fontWeight="bold"
            >
              {v.decision === 0 ? '●' : '✕'}
            </text>
          </g>
        ))}
      </svg>
      <small>
        ● {t('Accepted', 'Acceptée')} · ✕ {t('Denied', 'Refusée')} ·{' '}
        {t('Command number', 'Numéro de commande')}
      </small>
    </figure>
  )
}
function ImpactGraph({ model, threat, t }: { model: Model; threat: Threat; t: Translate }) {
  const byID = new Map(threat.assets.map((a) => [a.id, a]))
  function badge(id: string) {
    const a = byID.get(id)
    return (
      <span className={'chip ' + a?.impact}>
        {id} · {a?.health} / {a?.impact}
      </span>
    )
  }
  return (
    <div className="impact">
      <p>
        {t(
          'Predicted impacts only. Arrows run from prerequisite to dependent. No action applied.',
          'Conséquences estimées. Les flèches vont du prérequis vers le sujet dépendant. Aucune action appliquée.',
        )}
      </p>
      {model.dependencies.map((d, i) => (
        <div key={i}>
          {badge(d.prerequisite)}
          <strong>{d.required ? t('Required →', 'Obligatoire →') : t('Optional ⇢', 'Facultative ⇢')}</strong>
          {badge(d.dependent)}
        </div>
      ))}
    </div>
  )
}
function TraceTable({ trace, t }: { trace: Trace[]; t: Translate }) {
  return (
    <div className="workflow-table">
      <table>
        <thead>
          <tr>
            <th>{t('Step', 'Étape')}</th>
            <th>Code</th>
            <th>{t('Virtual ms', 'ms virtuelles')}</th>
            <th>{t('Confirmed', 'Confirmé')}</th>
            <th>{t('Reserved', 'Réservé')}</th>
            <th>{t('Effects', 'Effets')}</th>
            <th>{t('Locked', 'Verrouillé')}</th>
          </tr>
        </thead>
        <tbody>
          {trace.map((r, i) => (
            <tr key={i}>
              <td>{r.step}</td>
              <td>{r.code}</td>
              <td>{r.now}</td>
              <td>{r.confirmed.join(' / ')}</td>
              <td>{r.reserved.join(' / ')}</td>
              <td>{r.effects.join(' / ')}</td>
              <td>{String(r.locked)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  )
}
export default function VerificationLab({
  lang,
  subjects,
  relations,
  digest,
}: {
  digest: string | null
  lang: 'en' | 'fr'
  subjects: { id: string; role: string; criticality: string }[]
  relations: { source_id: string; target_id: string; required: boolean }[]
}) {
  const t = (en: string, fr: string) => (lang === 'en' ? en : fr)
  const [origin, setOrigin] = useState<string | null>(null)
  const [depth, setDepth] = useState(5),
    [mode, setMode] = useState('protected'),
    [verification, setVerification] = useState<Verification | null>(null),
    [campaign, setCampaign] = useState<Campaign | null>(null),
    [dosing, setDosing] = useState<Dosing | null>(null),
    [model, setModel] = useState<Model>(demo),
    [threat, setThreat] = useState<Threat | null>(null),
    [busy, setBusy] = useState(false),
    [error, setError] = useState('')
  function edit(v: Model) {
    setModel(v)
    setThreat(null)
    setError('')
  }
  function importSubjects() {
    setOrigin(digest)
    const ids = new Set(subjects.map((s) => s.id))
    edit({
      schema: demo.schema,
      sector: 'general',
      assets: subjects.map((s) => ({ ...s, zone: 'unclassified', health: 'unknown' })),
      dependencies: relations
        .filter((r) => ids.has(r.source_id) && ids.has(r.target_id))
        .map((r) => ({ dependent: r.source_id, prerequisite: r.target_id, required: r.required })),
    })
  }
  async function run(f: () => Promise<void>) {
    setBusy(true)
    setError('')
    try {
      await f()
    } catch (e) {
      setError(String(e))
    } finally {
      setBusy(false)
    }
  }
  function asset(i: number, v: Partial<Asset>) {
    edit({ ...model, assets: model.assets.map((a, j) => (i === j ? { ...a, ...v } : a)) })
  }
  return (
    <section className="discover-panel">
      <h2>{t('Threat and verification lab', 'Laboratoire de menaces et vérification')}</h2>
      <p>
        {t(
          'Host-only finite model and simulated effects. No QNX kernel or physical safety qualification.',
          'Modèle fini sur hôte et effets simulés. Aucune qualification du noyau QNX ni de la sûreté physique.',
        )}
      </p>
      <fieldset disabled={busy}>
        <h3>{t('Bounded runtime verification', 'Vérification bornée du runtime')}</h3>
        <label>
          {t('Model mode', 'Mode du modèle')}
          <select
            aria-label="Verification mode"
            value={mode}
            onChange={(e) => {
              setMode(e.target.value)
              setVerification(null)
            }}
          >
            <option value="protected">{t('Protected runtime', 'Exécution protégée')}</option>
            <option value="unmediated_baseline">
              {t('Hypothetical unmediated baseline', 'Référence hypothétique sans médiation')}
            </option>
          </select>
        </label>
        <label>
          {t('Maximum depth', 'Profondeur maximale')}
          <input
            aria-label="Verification depth"
            type="number"
            min={1}
            max={8}
            value={depth}
            onChange={(e) => {
              setDepth(Number(e.target.value))
              setVerification(null)
            }}
          />
        </label>
        <button
          onClick={() =>
            void run(async () => {
              setVerification(null)
              setVerification(
                await topologyRequest<Verification>('/api/verify/runtime', {
                  request: { schema: 'aegis.verify/v1', mode, depth, max_states: 50000 },
                }),
              )
            })
          }
        >
          {t('Verify runtime model', 'Vérifier le modèle du runtime')}
        </button>
        {verification && (
          <div>
            <h4>{t('Verification result', 'Résultat de vérification')}</h4>
            <p
              className={
                verification.verdict === 'bounded_pass'
                  ? 'verdict pass'
                  : verification.violated
                    ? 'verdict miss'
                    : 'verdict'
              }
            >
              Verdict: {verification.verdict}
            </p>
            <div className="metrics">
              <strong>
                {verification.states} {t('states', 'états')}
              </strong>
              <strong>{verification.transitions} transitions</strong>
              <strong>
                {t('Depth reached / requested', 'Profondeur atteinte / demandée')} ·{' '}
                {verification.deepest_discovered}/{verification.requested_depth}
              </strong>
            </div>
            <p>
              {t('Maximum observed effect', 'Effet maximal observé')}: {verification.max_effect_total} ·{' '}
              {t('Maximum reserved', 'Réservation maximale')}: {verification.max_reserved_total}
            </p>
            {verification.violated && (
              <p>
                {t('Violated property', 'Propriété violée')}: {verification.violated}
              </p>
            )}
            {verification.counterexample.length > 0 && (
              <TraceTable t={t} trace={verification.counterexample} />
            )}{' '}
            {verification.scope.map((s) => (
              <p key={s}>{s}</p>
            ))}
            <button onClick={() => save('aegis-verification.json', verification)}>
              {t('Export verification report', 'Exporter le rapport de vérification')}
            </button>
          </div>
        )}
        <h3>{t('Fault campaign', 'Campagne de défaillances')}</h3>
        <button
          onClick={() =>
            void run(async () => {
              setCampaign(null)
              setCampaign(await topologyRequest<Campaign>('/api/verify/campaign', {}))
            })
          }
        >
          {t('Run fault campaign', 'Lancer la campagne de défaillances')}
        </button>
        {campaign && (
          <div>
            <p>
              {campaign.passed}/{campaign.total} {t('fault cases passed', 'cas de défaillance réussis')}
            </p>
            <p>
              {campaign.mode} · {campaign.total - campaign.passed} {t('failures', 'échecs')}
            </p>
            <progress
              value={campaign.passed}
              max={campaign.total}
              aria-label={t('Cases passed', 'Cas réussis')}
            />
            {campaign.cases.map((c) => (
              <details key={c.id}>
                <summary>
                  {c.passed ? 'PASS' : 'FAIL'} · {c.id}
                </summary>
                <p>
                  {c.expected} · {c.observed}
                </p>
                <TraceTable t={t} trace={c.trace} />
              </details>
            ))}
            <button onClick={() => save('aegis-fault-campaign.json', campaign)}>
              {t('Export fault campaign', 'Exporter la campagne')}
            </button>
          </div>
        )}
        <h3>{t('Industrial dosing demo', 'Démonstration de dosage industriel')}</h3>
        <button
          onClick={() =>
            void run(async () => {
              setDosing(null)
              setDosing(await topologyRequest<Dosing>('/api/verify/dosing', {}))
            })
          }
        >
          {t('Run dosing demo', 'Lancer la démonstration de dosage')}
        </button>
        {dosing && (
          <div>
            <p>
              {dosing.accepted} {t('accepted', 'acceptées')} / {dosing.denied} {t('denied', 'refusées')} ·{' '}
              {dosing.protected_total} {t('protected', 'avec médiation')} / {dosing.baseline_total}{' '}
              {t('baseline units', 'unités sans médiation')}
            </p>
            <DosingPlot report={dosing} t={t} />
            <div className="workflow-table">
              <table>
                <thead>
                  <tr>
                    <th>{t('Command', 'Commande')}</th>
                    <th>{t('Controller', 'Contrôleur')}</th>
                    <th>{t('Decision', 'Décision')}</th>
                    <th>{t('Protected', 'Avec médiation')}</th>
                    <th>{t('Baseline', 'Référence')}</th>
                  </tr>
                </thead>
                <tbody>
                  {dosing.rows.map((r) => (
                    <tr key={r.command}>
                      <td>{r.command}</td>
                      <td>{r.controller === 0 ? 'A' : 'B'}</td>
                      <td>{r.decision}</td>
                      <td>{r.protected_total}</td>
                      <td>{r.baseline_total}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
            <button onClick={() => save('aegis-dosing.json', dosing)}>
              {t('Export dosing report', 'Exporter le rapport de dosage')}
            </button>
          </div>
        )}
        <h3 id="threats">{t('Declared threat model', 'Modèle de menace déclaré')}</h3>
        <button
          onClick={() => {
            setOrigin(null)
            edit(demo)
          }}
        >
          {t('Load dependency demo', 'Charger les dépendances de démonstration')}
        </button>{' '}
        <button disabled={!subjects.length} onClick={importSubjects}>
          {t('Import declared dependency model', 'Importer le modèle de dépendances déclaré')}
        </button>
        <p>
          {t(
            'Only declared subjects and dependencies between them are imported; initial health unknown. Review dependency direction and required flag.',
            'Seuls les sujets déclarés et leurs dépendances mutuelles sont importés ; état initial inconnu. Vérifiez le sens et le caractère obligatoire.',
          )}
        </p>
        {origin && (
          <p>
            {t('Imported subjects', 'Sujets importés')} · <code>{origin}</code>{' '}
            {digest !== origin && t('Stale · previous inventory', 'Obsolète · ancien inventaire')}
          </p>
        )}
        <label>
          {t('Sector', 'Secteur')}
          <select value={model.sector} onChange={(e) => edit({ ...model, sector: e.target.value })}>
            {['industrial', 'robotics', 'medical', 'mobility', 'general'].map((x) => (
              <option key={x}>{x}</option>
            ))}
          </select>
        </label>
        {model.assets.map((a, i) => (
          <div className="editor-row" key={i}>
            <label>
              ID
              <input
                aria-label={'Threat asset ID ' + i}
                value={a.id}
                onChange={(e) => asset(i, { id: e.target.value })}
              />
            </label>
            <label>
              {t('Role', 'Rôle')}
              <input value={a.role} onChange={(e) => asset(i, { role: e.target.value })} />
            </label>
            <label>
              Zone
              <input value={a.zone} onChange={(e) => asset(i, { zone: e.target.value })} />
            </label>
            <label>
              {t('Criticality', 'Criticité')}
              <select value={a.criticality} onChange={(e) => asset(i, { criticality: e.target.value })}>
                {['unknown', 'low', 'medium', 'high', 'critical'].map((x) => (
                  <option key={x}>{x}</option>
                ))}
              </select>
            </label>
            <label>
              {t('Health', 'État')}
              <select
                aria-label={'Threat health ' + i}
                value={a.health}
                onChange={(e) => asset(i, { health: e.target.value })}
              >
                {['unknown', 'healthy', 'unavailable', 'compromised'].map((x) => (
                  <option key={x}>{x}</option>
                ))}
              </select>
            </label>
            <button
              onClick={() =>
                edit({
                  ...model,
                  assets: model.assets.filter((_, j) => i !== j),
                  dependencies: model.dependencies.filter(
                    (d) => d.dependent !== a.id && d.prerequisite !== a.id,
                  ),
                })
              }
            >
              −
            </button>
          </div>
        ))}
        <button
          onClick={() =>
            edit({
              ...model,
              assets: [
                ...model.assets,
                { id: '', role: 'service', zone: 'unclassified', criticality: 'unknown', health: 'unknown' },
              ],
            })
          }
        >
          {t('Add threat asset', 'Ajouter un actif')}
        </button>
        {model.dependencies.map((d, i) => (
          <div className="editor-row" key={i}>
            {(['dependent', 'prerequisite'] as const).map((k) => (
              <label key={k}>
                {k}
                <select
                  value={d[k]}
                  onChange={(e) =>
                    edit({
                      ...model,
                      dependencies: model.dependencies.map((x, j) =>
                        i === j ? { ...x, [k]: e.target.value } : x,
                      ),
                    })
                  }
                >
                  <option value="">—</option>
                  {model.assets.map((a, j) => (
                    <option key={j} value={a.id}>
                      {a.id}
                    </option>
                  ))}
                </select>
              </label>
            ))}
            <label>
              <input
                type="checkbox"
                checked={d.required}
                onChange={(e) =>
                  edit({
                    ...model,
                    dependencies: model.dependencies.map((x, j) =>
                      i === j ? { ...x, required: e.target.checked } : x,
                    ),
                  })
                }
              />
              {t('Required', 'Obligatoire')}
            </label>
            <button
              onClick={() => edit({ ...model, dependencies: model.dependencies.filter((_, j) => i !== j) })}
            >
              −
            </button>
          </div>
        ))}
        <button
          onClick={() =>
            edit({
              ...model,
              dependencies: [...model.dependencies, { dependent: '', prerequisite: '', required: true }],
            })
          }
        >
          {t('Add threat dependency', 'Ajouter une dépendance')}
        </button>{' '}
        <button
          onClick={() =>
            void run(async () => {
              setThreat(null)
              setThreat(await topologyRequest<Threat>('/api/threat/analyze', { model }))
            })
          }
        >
          {t('Analyze threat model', 'Analyser le modèle de menace')}
        </button>
        {threat && (
          <div>
            <h4>{t('Dependency impact', 'Impact des dépendances')}</h4>
            <ImpactGraph model={model} threat={threat} t={t} />
            <div className="workflow-table">
              <table>
                <thead>
                  <tr>
                    <th>{t('Asset', 'Actif')}</th>
                    <th>{t('Health', 'État')}</th>
                    <th>Impact</th>
                    <th>Causes</th>
                  </tr>
                </thead>
                <tbody>
                  {threat.assets.map((a) => (
                    <tr key={a.id}>
                      <td>{a.id}</td>
                      <td>{a.health}</td>
                      <td>
                        <span className={'chip ' + a.impact}>{a.impact}</span>
                      </td>
                      <td>{a.causes.join(', ')}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
            <p>
              {threat.boundaries.length} {t('cross-zone dependencies', 'dépendances entre zones')}
            </p>
            <details>
              <summary>
                STRIDE / {t('cyberphysical review', 'revue cyberphysique')} ({threat.findings.length})
              </summary>
              <div className="diff-list">
                {threat.findings.map((f, i) => (
                  <p key={i}>
                    {f.asset} · {f.category} · {f.scenario} → {f.control} ({f.status})
                  </p>
                ))}
              </div>
            </details>
            {threat.warnings.map((w) => (
              <p key={w}>{w}</p>
            ))}
            <button
              onClick={() =>
                save('aegis-threat-review.json', { source_snapshot_sha256: origin, model, report: threat })
              }
            >
              {t('Export threat review', 'Exporter la revue de menace')}
            </button>
          </div>
        )}
      </fieldset>
      {busy && <p role="status">{t('Analyzing…', 'Analyse…')}</p>}
      {error && <PrivateError message={error} t={t} />}
    </section>
  )
}
