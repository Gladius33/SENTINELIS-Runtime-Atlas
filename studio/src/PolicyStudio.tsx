import { PrivateError, useDraft } from './presentation'
import { useState } from 'react'
import { topologyRequest } from './TopologyPanel'
type Pair = { from: string; to: string }
type Binding = { subject: string; security_type: string }
type Policy = { schema: string; types: Binding[]; allow: Pair[]; forbid: Pair[]; no_path: Pair[] }
type Stage = {
  mode: string
  intent: Policy
  source: string
  intent_sha256: string
  fragment: string
  fragment_sha256: string
  warnings: string[]
  explicit_edges: number
}
const demo: Policy = {
  schema: 'aegis.channel-policy/v1',
  types: [
    { subject: 'controller', security_type: 'aegis_controller_t' },
    { subject: 'guard', security_type: 'aegis_guard_t' },
    { subject: 'actuator', security_type: 'aegis_actuator_t' },
  ],
  allow: [
    { from: 'controller', to: 'guard' },
    { from: 'guard', to: 'actuator' },
  ],
  forbid: [{ from: 'controller', to: 'actuator' }],
  no_path: [],
}
const demoSource =
  'channel-policy v1\nbind controller aegis_controller_t\nbind guard aegis_guard_t\nbind actuator aegis_actuator_t\nallow controller guard\nallow guard actuator\nforbid controller actuator\n'
export default function PolicyStudio({
  lang,
  subjects,
  digest,
}: {
  digest: string | null
  lang: 'en' | 'fr'
  subjects: { id: string; kind: string }[]
}) {
  const t = (en: string, fr: string) => (lang === 'en' ? en : fr)
  const [origin, setOrigin] = useState<string | null>(null)
  const [p, setP] = useState<Policy>(demo),
    [stage, setStage] = useState<Stage | null>(null),
    [busy, setBusy] = useState(false),
    [error, setError] = useState(''),
    [source, setSource] = useState(demoSource),
    [dirty, setDirty] = useState(false)
  function edit(v: Policy) {
    setP(v)
    setStage(null)
    setError('')
    setDirty(true)
  }
  function accept(v: Stage) {
    setP(v.intent)
    setSource(v.source)
    setStage(v)
    setDirty(false)
  }
  async function compile() {
    setBusy(true)
    setStage(null)
    setError('')
    try {
      accept(await topologyRequest<Stage>('/api/policy/compile', { source }))
      setOrigin(null)
    } catch (e) {
      setError(String(e))
    } finally {
      setBusy(false)
    }
  }
  async function run() {
    setBusy(true)
    setStage(null)
    setError('')
    try {
      accept(await topologyRequest<Stage>('/api/policy/stage', { policy: p }))
    } catch (e) {
      setError(String(e))
    } finally {
      setBusy(false)
    }
  }
  function download(name: string, data: string) {
    const u = URL.createObjectURL(new Blob([data], { type: 'text/plain' }))
    const a = document.createElement('a')
    a.href = u
    a.download = name
    a.click()
    URL.revokeObjectURL(u)
  }
  const draftProps = useDraft(source)
  return (
    <section className="discover-panel" id="policy">
      <h2>{t('QNX channel policy studio', 'Studio de politiques de canaux QNX')}</h2>
      <p>
        {t(
          'Review-only fragment. Observed topology never grants access automatically.',
          'Fragment pour revue uniquement. La topologie observée ne confère jamais automatiquement des droits.',
        )}
      </p>
      {origin && (
        <p>
          {t('Subject import', 'Import des sujets')} · <code>{origin}</code>{' '}
          {origin !== digest &&
            t('Previous inventory · review again', 'Ancien inventaire · nouvelle revue nécessaire')}
        </p>
      )}
      <fieldset disabled={busy}>
        <button
          onClick={() => {
            setOrigin(null)
            edit(demo)
          }}
        >
          {t('Load mediation example', 'Charger l’exemple de médiation')}
        </button>{' '}
        <button
          disabled={!subjects.length}
          onClick={() => {
            setOrigin(digest)
            edit({
              schema: demo.schema,
              types: subjects.map((s, i) => ({
                subject: s.id,
                security_type: 'aegis_subject_' + (i + 1) + '_t',
              })),
              allow: [],
              forbid: [],
              no_path: [],
            })
          }}
        >
          {t('Import declared subjects without grants', 'Importer les sujets sans autorisation')}
        </button>
        <label>
          {t('Import policy intent', 'Importer une intention de politique')}
          <input
            type="file"
            accept=".json,application/json"
            onChange={(e) => {
              const f = e.target.files?.[0]
              if (!f) return
              if (f.size > 1048576) {
                setError('File too large')
                return
              }
              setBusy(true)
              void f
                .text()
                .then(async (v) => {
                  const candidate: Policy = JSON.parse(v)
                  const result = await topologyRequest<Stage>('/api/policy/stage', { policy: candidate })
                  accept(result)
                  setOrigin(null)
                })
                .catch((e) => setError(String(e)))
                .finally(() => setBusy(false))
            }}
          />
        </label>
        <h3>{t('Policy source', 'Source de politique')}</h3>
        <p>
          {t(
            'Compile text or stage the graphical draft to synchronize both views. Unvalidated text never changes the graphical intent.',
            'Compilez le texte ou validez le brouillon graphique pour synchroniser les vues. Le texte non validé ne modifie pas l’intention graphique.',
          )}
        </p>
        <textarea
          aria-label="Channel policy source"
          rows={9}
          {...draftProps}
          onChange={(e) => {
            setSource(e.target.value)
            setStage(null)
            setDirty(true)
            setError('')
          }}
        />
        <button onClick={() => void compile()}>
          {t('Compile policy source', 'Compiler la source de politique')}
        </button>
        {dirty && (
          <p role="status">
            {t(
              'Unvalidated edits: no review bundle available.',
              'Modifications non validées : aucun dossier de revue disponible.',
            )}
          </p>
        )}
        <h3>{t('Security type bindings', 'Types de sécurité')}</h3>
        {p.types.map((v, i) => (
          <div className="editor-row" key={i}>
            <input
              aria-label={'Policy subject ' + i}
              value={v.subject}
              onChange={(e) =>
                edit({
                  ...p,
                  types: p.types.map((x, j) => (i === j ? { ...x, subject: e.target.value } : x)),
                })
              }
            />
            <input
              aria-label={'Security type ' + i}
              value={v.security_type}
              onChange={(e) =>
                edit({
                  ...p,
                  types: p.types.map((x, j) => (i === j ? { ...x, security_type: e.target.value } : x)),
                })
              }
            />
            <button onClick={() => edit({ ...p, types: p.types.filter((_, j) => i !== j) })}>−</button>
          </div>
        ))}
        <button
          onClick={() => edit({ ...p, types: [...p.types, { subject: '', security_type: 'aegis_new_t' }] })}
        >
          {t('Add type binding', 'Ajouter un type')}
        </button>
        {(['allow', 'forbid', 'no_path'] as const).map((key) => (
          <div key={key}>
            <h3>{key}</h3>
            {p[key].map((v, i) => (
              <div className="editor-row" key={i}>
                {(['from', 'to'] as const).map((side) => (
                  <select
                    key={side}
                    aria-label={key + ' ' + side + ' ' + i}
                    value={v[side]}
                    onChange={(e) =>
                      edit({
                        ...p,
                        [key]: p[key].map((x, j) => (i === j ? { ...x, [side]: e.target.value } : x)),
                      })
                    }
                  >
                    <option value="">—</option>
                    {p.types.map((x, j) => (
                      <option key={j} value={x.subject}>
                        {x.subject}
                      </option>
                    ))}
                  </select>
                ))}
                <button onClick={() => edit({ ...p, [key]: p[key].filter((_, j) => i !== j) })}>−</button>
              </div>
            ))}
            <button onClick={() => edit({ ...p, [key]: [...p[key], { from: '', to: '' }] })}>+ {key}</button>
          </div>
        ))}
        <button onClick={() => void run()}>{t('Stage QNX policy', 'Préparer la politique QNX')}</button>{' '}
        <button onClick={() => download('channel-policy.json', JSON.stringify(p, null, 2))}>
          {t('Export policy intent', 'Exporter l’intention')}
        </button>
      </fieldset>
      {error && <PrivateError message={error} t={t} />}
      {stage && (
        <div>
          <h3>{t('Review-only fragment', 'Fragment pour revue')}</h3>
          <div className="flow-list">
            {(['allow', 'forbid', 'no_path'] as const).map((kind) => (
              <div key={kind}>
                <strong>{kind}</strong>
                {stage.intent[kind].map((r, i) => (
                  <p key={i} className={kind === 'allow' ? 'factory-net' : 'factory-bus'}>
                    {r.from} {kind === 'allow' ? '→' : '↛'} {r.to}
                  </p>
                ))}
              </div>
            ))}
          </div>
          <p className="notice">
            {t(
              'Declared intent → Studio validation → generated fragment. Native QNX compilation, policy loading and kernel enforcement remain unverified.',
              'Intention déclarée → validation Studio → fragment généré. Compilation QNX native, chargement de la politique et application par le noyau non vérifiés.',
            )}
          </p>
          <p>
            {t('Intent', 'Intention')} SHA-256: <code>{stage.intent_sha256}</code>
          </p>
          <p>
            {stage.explicit_edges} {t('explicit edges', 'relations explicites')} · SHA-256:{' '}
            <code>{stage.fragment_sha256}</code>
          </p>
          <pre>{stage.fragment}</pre>
          {stage.warnings.map((w) => (
            <p key={w}>{w}</p>
          ))}
          <button onClick={() => download('aegis-fragment.secpol', stage.fragment)}>
            {t('Export secpol fragment', 'Exporter le fragment secpol')}
          </button>{' '}
          <button onClick={() => download('channel-policy.aegis', stage.source)}>
            {t('Export validated policy source', 'Exporter la source de politique validée')}
          </button>{' '}
          <button
            onClick={() =>
              download(
                'aegis-policy-review.json',
                JSON.stringify({ schema: 'aegis.policy-review/v1', ...stage }, null, 2),
              )
            }
          >
            {t('Export policy review bundle', 'Exporter le dossier de revue')}
          </button>
        </div>
      )}
    </section>
  )
}
