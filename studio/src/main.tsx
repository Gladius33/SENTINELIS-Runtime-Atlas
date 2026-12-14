import { warning } from './warnings'
import { PrivateError, Presentation, presentationGraph } from './presentation'
import { useMemo, useState, useRef } from 'react'
import { createRoot } from 'react-dom/client'
import { factoryIndex, withProjection } from './industrial'
import { AssetInfo } from './AssetInfo'
import type { GraphNode } from './types'
import './styles.css'
import FactoryView from './FactoryView'
import DiscoverPanel from './DiscoverPanel'
import TopologyPanel, { type Projection } from './TopologyPanel'
import { annotation, globalDetails, stageDetails, useTiming } from './timing'
import Navigation, { navigate } from './Navigation'
import DeadlineInspector from './DeadlineInspector'
import WorkflowLab from './WorkflowLab'
import VerificationLab from './VerificationLab'
import EvidenceStudio from './EvidenceStudio'
import syntheticDemo from '../../examples/synthetic-inventory.json'
import { identify, type SnapshotSource } from './snapshot.mjs'
import { download } from './download'
function App() {
  const [presenting, setPresenting] = useState(false)
  const [source, setSource] = useState<SnapshotSource | null>(null),
    [selection, setSelection] = useState<GraphNode | null>(null),
    [error, setError] = useState(''),
    [subjects, setSubjects] = useState<Record<string, string>>({}),
    [lang, setLang] = useState<'en' | 'fr'>('en')
  const [projection, setProjection] = useState<Projection | null>(null),
    [jump, setJump] = useState<{ id: string } | null>(null),
    [criticality, setCriticality] = useState<Record<string, string>>({}),
    [declared, setDeclared] = useState<
      { source_id: string; target_id: string; kind: string; facet: 'declared'; required: boolean }[]
    >([]),
    [peer, setPeer] = useState('')
  const timing = useTiming()
  const graph = source?.graph
  const t = (en: string, fr: string) => (lang === 'en' ? en : fr)
  const active = useMemo(() => {
    if (!graph) return
    const complete = withProjection(graph, projection?.graph)
    return presenting ? presentationGraph(complete, t) : complete
  }, [graph, projection, presenting, lang])
  const index = useMemo(() => active && factoryIndex(active), [active])
  const asset = selection && index?.assets.get(selection.node_id)
  function select(n: GraphNode) {
    setSelection(n)
    setPeer('')
  }
  function focus(id: string, machine = false) {
    const n = index?.byId.get(id)
    if (n) {
      select(n)
      setJump({ id: machine ? (index?.path(id).find((a) => a.kind === 'machine')?.id ?? id) : id })
      navigate('topology')
    }
  }

  const generation = useRef(0)
  const [captureRevision, setCaptureRevision] = useState(0)
  function resetModel() {
    generation.current++
    setCaptureRevision(generation.current)
    setProjection(null)
    setCriticality({})
    setDeclared([])
    setJump(null)
    timing.setOverlay(false)
    setPeer('')
  }
  const pending = useRef(0)
  const dirty = useRef(false)
  dirty.current = !!(Object.keys(subjects).length || declared.length || Object.keys(criticality).length)
  async function load(value: unknown, origin: SnapshotSource['origin']) {
    const request = ++pending.current
    try {
      if (value instanceof File) {
        if (value.size > 8388608) throw Error(t('Inventory too large', 'Inventaire trop volumineux'))
        value = JSON.parse(await value.text())
      }
      const next = await identify(value, origin)
      if (request !== pending.current) return false
      if (
        dirty.current &&
        !confirm(
          t(
            'Replace this inventory and clear roles, criticality and dependencies? Cancel to export your draft first.',
            'Remplacer cet inventaire et effacer rôles, criticités et dépendances ? Annulez pour exporter le brouillon.',
          ),
        )
      )
        return false
      setSource(next)
      resetModel()
      setSelection(null)
      setSubjects({})
      setError('')
      return true
    } catch (e) {
      if (request === pending.current)
        setError(t('Inventory rejected', 'Inventaire rejeté') + ' · ' + String(e))
      return false
    }
  }
  function exportProjection() {
    if (!projection) return
    download('aegis-topology.json', JSON.stringify(projection, null, 2))
  }
  function exportInventory() {
    if (source) download('aegis-inventory.json', source.text)
  }
  function save() {
    if (!graph || !source) return
    const data = {
      schema: 'aegis.subject-draft/v1',
      target: graph.target,
      source_snapshot_sha256: source.digest,
      source_origin: source.origin,
      subjects: Object.entries(subjects).map(([node_id, role]) => ({
        node_id,
        role,
        criticality: criticality[node_id] ?? 'unknown',
        facet: 'declared',
      })),
      relations: declared,
    }
    download('subjects-draft.json', JSON.stringify(data, null, 2))
  }
  return (
    <Presentation.Provider value={presenting}>
      <Navigation
        presenting={presenting}
        togglePresentation={() => setPresenting((v) => !v)}
        loaded={!!source}
        lang={lang}
        t={t}
        toggle={() => setLang(lang === 'en' ? 'fr' : 'en')}
      />
      <main
        onChange={(e) => {
          if (e.target instanceof HTMLInputElement && e.target.type === 'file') e.target.value = ''
        }}
      >
        {presenting && (
          <p className="presentation-notice">
            {t(
              'Presentation · Connection and raw diagnostics hidden. Exports remain private and unchanged.',
              'Présentation · Connexion et diagnostics bruts masqués. Les exports restent privés et inchangés.',
            )}
          </p>
        )}
        <div className="rc-banner">
          <strong>0.1.0-rc.1 · {t('Experimental lab release', 'Version expérimentale de laboratoire')}</strong>
          <p>
            {t(
              'Host-tested engineering tools. Native QNX simulator results documented. No automatic policy activation.',
              'Outils qualifiés sur hôte. Résultats natifs sur simulateur QNX documentés. Aucune activation automatique de politique.',
            )}
          </p>
        </div>
        <section id="discover">
          <h1>SENTINELIS Runtime Atlas</h1>
          <p className="version">Industrial Security &amp; Real-Time Engineering for QNX 8.0</p>
          <DiscoverPanel lang={lang} onSnapshot={(s) => load(s, 'discovery')} />
          <h2 id="inventory">{t('Inventory', 'Inventaire')}</h2>
          <button onClick={() => void load(syntheticDemo, 'synthetic')}>
            {t('Load synthetic demo', 'Charger la démonstration synthétique')}
          </button>
          <p className="version">
            {t(
              'The synthetic demo is not captured from a QNX machine.',
              'La démonstration synthétique ne provient pas d’une machine QNX.',
            )}
          </p>

          <label>
            {t('Load inventory', 'Charger un inventaire')}{' '}
            <input
              type="file"
              accept=".json,application/json"
              onChange={(e) => {
                const f = e.target.files?.[0]
                e.target.value = ''
                if (f) void load(f, 'import')
              }}
            />
          </label>
          {!source && (
            <p>
              {t(
                'Load an inventory to explore topology and declare subjects.',
                'Chargez un inventaire pour explorer la topologie et déclarer les sujets.',
              )}
            </p>
          )}
          {error && <PrivateError message={error} t={t} />}
          {graph && source && active && index && (
            <>
              <p>
                <strong>
                  {source.origin === 'import'
                    ? t('Imported', 'Importé')
                    : source.origin === 'synthetic'
                      ? t('Generated · synthetic', 'Généré · synthétique')
                      : t('Discovery', 'Découverte')}
                </strong>{' '}
                · {t('Loaded', 'Chargé')} {source.loadedAt} ·{' '}
                {t('Capture time unavailable', 'Heure de collecte indisponible')}
                <br />
                <code>
                  {t('Normalized snapshot', 'Instantané normalisé')} SHA-256: {source.digest}
                </code>
              </p>
              <TopologyPanel
                key={captureRevision}
                snapshot={graph}
                lang={lang}
                onProjection={(p) => {
                  if (generation.current !== captureRevision) return
                  if (p.source_snapshot_sha256 !== source.digest)
                    throw Error(t('Snapshot mismatch', 'Empreinte différente'))
                  setProjection(p)
                }}
              />
              {projection && (
                <button onClick={exportProjection}>
                  {t('Export topology with provenance', 'Exporter la topologie avec provenance')}
                </button>
              )}
              {projection && (
                <p>
                  <code>SHA-256: {projection.source_snapshot_sha256}</code>
                </p>
              )}
              {projection?.warnings.map((w) => (
                <p key={w}>{warning(w, t)}</p>
              ))}
              <p className="notice">
                {t(
                  'A new inventory resets the selection, roles and dependencies. Export your draft first.',
                  'Un nouvel inventaire réinitialise la sélection, les rôles et les dépendances. Exportez votre brouillon au préalable.',
                )}
              </p>
              <button onClick={exportInventory}>{t('Export inventory', 'Exporter l’inventaire')}</button>
              <button
                onClick={() =>
                  download(
                    'aegis-map.json',
                    JSON.stringify({
                      schema: 'aegis.studio-map/v1',
                      source_snapshot_sha256: source.digest,
                      source_origin: source.origin,
                      inventory: graph,
                      projection,
                      declarations: declared,
                    }),
                  )
                }
              >
                {t('Export full map', 'Exporter la carte complète')}
              </button>
              <div className="workspace" id="topology">
                <FactoryView
                  key={captureRevision}
                  graph={active}
                  index={index}
                  t={t}
                  select={select}
                  selection={selection}
                  declared={declared}
                  jump={jump}
                  timing={timing}
                />
                <aside id="subjects" key={selection?.node_id}>
                  <div className="pinned">
                    <strong>
                      {(selection && index.byId.get(selection.node_id)?.label) ?? t('Subjects', 'Sujets')}
                    </strong>
                    <button onClick={save}>
                      {t('Export subject draft', 'Exporter les sujets déclarés')}
                    </button>
                  </div>
                  {selection ? (
                    <>
                      <code>{selection.node_id}</code>
                      {timing.overlay && timing.trace && (
                        <div className="event">
                          <strong>{annotation(timing.trace, selection.node_id, t)}</strong>
                          <small>{timing.trace.label}</small>
                          <small>{globalDetails(timing.trace, t)}</small>
                          <small>{stageDetails(timing.trace, selection.node_id, t)}</small>
                          <button onClick={timing.showTrace}>
                            {t('Return to trace', 'Retour à la trace')}
                          </button>
                        </div>
                      )}
                      {asset && (
                        <>
                          <p>
                            {index
                              .path(asset.id)
                              .slice(0, -1)
                              .map((a) => a.name)
                              .join(' / ')}
                          </p>
                          <AssetInfo asset={asset} t={t} />
                        </>
                      )}
                      <p>{t('Equipment health unknown', 'État de santé inconnu')}</p>
                      <p>
                        {selection.kind} · {selection.facet}
                      </p>
                      <label>
                        {t('Declare subject role', 'Déclarer le rôle du sujet')}
                        <select
                          aria-label={t('Declare subject role', 'Déclarer le rôle du sujet')}
                          value={subjects[selection.node_id] ?? ''}
                          onChange={(e) => {
                            const role = e.target.value
                            setSubjects((prev) => {
                              const next = { ...prev }
                              if (role) next[selection.node_id] = role
                              else delete next[selection.node_id]
                              return next
                            })
                          }}
                        >
                          <option value="">—</option>
                          {['sensor', 'controller', 'actuator', 'service', 'shared_resource'].map((r) => (
                            <option key={r}>{r}</option>
                          ))}
                        </select>
                      </label>
                      <label>
                        {t('Criticality', 'Criticité')}
                        <select
                          aria-label={t('Criticality', 'Criticité')}
                          value={criticality[selection.node_id] ?? 'unknown'}
                          onChange={(e) =>
                            setCriticality((p) => ({ ...p, [selection.node_id]: e.target.value }))
                          }
                        >
                          {['unknown', 'low', 'medium', 'high', 'critical'].map((v) => (
                            <option key={v}>{v}</option>
                          ))}
                        </select>
                      </label>
                      <h3>{t('Declare dependency', 'Déclarer une dépendance')}</h3>
                      <select
                        aria-label={t('Dependency target', 'Cible de dépendance')}
                        value={peer}
                        onChange={(e) => setPeer(e.target.value)}
                      >
                        <option value="">—</option>
                        {active.nodes
                          .filter((n) => n.node_id !== selection.node_id)
                          .map((n) => (
                            <option key={n.node_id} value={n.node_id}>
                              {n.label} ({n.node_id})
                            </option>
                          ))}
                      </select>
                      <button
                        disabled={!peer || peer === selection.node_id}
                        onClick={() => {
                          if (
                            !declared.some((e) => e.source_id === selection.node_id && e.target_id === peer)
                          )
                            setDeclared((p) => [
                              ...p,
                              {
                                source_id: selection.node_id,
                                target_id: peer,
                                kind: 'declared_dependency',
                                required: true,
                                facet: 'declared',
                              },
                            ])
                        }}
                      >
                        {t('Add declared relation', 'Ajouter une relation déclarée')}
                      </button>
                      <details open>
                        <summary>{t('Provenance', 'Provenance')}</summary>
                        <p>
                          {source.origin} · {source.loadedAt} · {t('Loaded', 'Chargé')}
                        </p>
                        <code>SHA-256 · {source.digest}</code>
                        <p>
                          {asset
                            ? 'factory_lab:' + asset.line
                            : selection.kind === 'section'
                              ? selection.node_id.slice(6)
                              : selection.kind === 'process' &&
                                  graph.sections.some((s) => s.id === 'processes')
                                ? 'processes'
                                : '—'}
                        </p>
                        {!presenting &&
                          projection?.annotations
                            .filter((a) => a.id === selection.node_id)
                            .map((a) => (
                              <div key={a.id}>
                                {Object.entries(a.attributes).map(([k, v]) => (
                                  <p key={k}>
                                    {k}: {v}
                                  </p>
                                ))}
                                {a.sources.map((s) => (
                                  <p key={s.section + ':' + s.line}>
                                    {s.section}:{s.line || 'section'}
                                  </p>
                                ))}
                              </div>
                            ))}
                      </details>
                      {['source_id', 'target_id'].map((side, i) => {
                        const edges = active.relations.filter(
                          (e) => e[side as 'source_id' | 'target_id'] === selection.node_id,
                        )
                        return (
                          <details key={side}>
                            <summary>
                              {i ? t('Incoming', 'Entrantes') : t('Outgoing', 'Sortantes')} ({edges.length})
                            </summary>
                            {edges.map((e, j) => (
                              <div key={j}>
                                <button onClick={() => focus(i ? e.source_id : e.target_id)}>
                                  {i ? e.source_id : e.target_id}
                                </button>
                                <small>
                                  {e.kind} · {e.facet}
                                </small>
                                {projection?.annotations
                                  .find(
                                    (a) => a.id === 'edge:' + e.source_id + '|' + e.kind + '|' + e.target_id,
                                  )
                                  ?.sources.map((s, k) => (
                                    <p key={k}>
                                      {s.section}:{s.line || 'section'}
                                    </p>
                                  ))}
                              </div>
                            ))}
                          </details>
                        )
                      })}
                    </>
                  ) : (
                    <p>{t('Select a node', 'Sélectionnez un nœud')}</p>
                  )}
                  <h3>{t('Declared dependencies', 'Dépendances déclarées')}</h3>
                  {declared.map((e, i) => (
                    <p key={i}>
                      {e.source_id} → {e.target_id}{' '}
                      <label>
                        <input
                          type="checkbox"
                          checked={e.required}
                          onChange={() =>
                            setDeclared((rows) =>
                              rows.map((row) => (row === e ? { ...row, required: !row.required } : row)),
                            )
                          }
                        />
                        {t('Required', 'Obligatoire')}
                      </label>
                      <button onClick={() => setDeclared((p) => p.filter((_, j) => i !== j))}>
                        {t('Remove', 'Retirer')}
                      </button>
                    </p>
                  ))}
                </aside>
              </div>
              <h2>{t('Probe results', 'Résultats des collectes')}</h2>
              {graph.sections.map((s) => (
                <details key={s.id}>
                  <summary>
                    {s.id} —{' '}
                    {s.exit_code === 0
                      ? t('completed', 'terminé')
                      : t('unavailable / failed', 'indisponible / échec')}
                  </summary>
                  {presenting ? (
                    <p>{t('Raw collection hidden', 'Collecte brute masquée')}</p>
                  ) : (
                    <pre>{s.output}</pre>
                  )}
                </details>
              ))}
            </>
          )}
        </section>
        <DeadlineInspector
          timing={timing}
          locate={(id) => {
            focus(id, true)
          }}
          graph={active ?? null}
          lang={lang}
          declared={declared}
        />
        <div id="workflow">
          <WorkflowLab
            lang={lang}
            digest={source?.digest ?? null}
            subjects={Object.entries(subjects).map(([id, kind]) => ({
              id,
              kind,
              attributes: { criticality: criticality[id] ?? 'unknown' },
            }))}
          />
        </div>
        <div id="verify">
          <VerificationLab
            digest={source?.digest ?? null}
            lang={lang}
            subjects={Object.entries(subjects).map(([id, role]) => ({
              id,
              role,
              criticality: criticality[id] ?? 'unknown',
            }))}
            relations={declared}
          />
        </div>
        <div id="evidence">
          {source && (
            <section className="discover-panel">
              <h2>{t('Evidence provenance', 'Provenance des preuves')}</h2>
              <p>
                {t('Normalized snapshot', 'Instantané normalisé')} · {source.origin} · SHA-256{' '}
                <code>{source.digest}</code>
              </p>
              {projection && (
                <p>
                  {t('Topology source', 'Source topologique')} · SHA-256{' '}
                  <code>{projection.source_snapshot_sha256}</code>
                </p>
              )}
              {timing.trace && (
                <p>
                  {t('Separate application event', 'Événement applicatif distinct')} · {timing.trace.label} ·
                  SHA-256 <code>{timing.trace.digest}</code>
                </p>
              )}
              <small>
                {t(
                  'A matching ID links views. It does not establish a shared capture time or cause.',
                  'Un identifiant commun relie les vues. Il ne prouve ni la simultanéité ni la causalité.',
                )}
              </small>
            </section>
          )}
          <EvidenceStudio lang={lang} />
        </div>
      </main>
    </Presentation.Provider>
  )
}
createRoot(document.getElementById('root')!).render(<App />)
