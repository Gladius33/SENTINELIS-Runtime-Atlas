import { useLayoutEffect, useEffect, useMemo, useRef, useState } from 'react'
import { navigate } from './Navigation'
import { annotation, globalDetails, stageDetails, type Timing } from './timing'
import type { GraphNode, GraphSnapshot, Relation } from './types'
import { neighbors, scopeNodes, type Index, type Translate } from './industrial'
import { AssetInfo } from './AssetInfo'
import { place, route, width, height } from './layout'

const pageSize = 48
const colors = {
  lab_contains: '#7999b4',
  lab_network_attachment: '#50d9c2',
  lab_local_attachment: '#ffc375',
  declared_dependency: '#c7a2ff',
  receive_wait: '#76c8ff',
  experimental_flow: '#ff90bc',
}
function color(kind: string) {
  return Object.hasOwn(colors, kind) ? colors[kind as keyof typeof colors] : '#a8bfd3'
}
function clip(text: string, n = 26) {
  return text.length > n ? text.slice(0, n - 1) + '…' : text
}
export default function FactoryView({
  graph,
  index,
  t,
  select,
  selection,
  declared,
  jump,
  timing,
}: {
  graph: GraphSnapshot
  index: Index
  t: Translate
  select: (n: GraphNode) => void
  selection: GraphNode | null
  declared: (Relation & { required: boolean })[]
  timing: Timing
  jump: { id: string } | null
}) {
  const [scope, setScope] = useState(index.root),
    [query, setQuery] = useState(''),
    [mode, setMode] = useState('all')
  const [kind, setKind] = useState(''),
    [facet, setFacet] = useState(''),
    [relation, setRelation] = useState(''),
    [page, setPage] = useState(0)
  const [global, setGlobal] = useState(true),
    [manualZoom, setZoom] = useState<number | null>(null)
  const [box, setBox] = useState({ width: 0, height: 0 })
  const [focused, setFocused] = useState('')
  const [fullyVisible, setFullyVisible] = useState(0)
  const viewport = useRef<HTMLDivElement>(null)
  const event = timing.overlay ? timing.trace : null
  const edges = useMemo<Relation[]>(() => {
    const flow =
      event?.report.stages.slice(1).map((s, i) => ({
        source_id: event.report.stages[i].node_id,
        target_id: s.node_id,
        kind: 'experimental_flow',
        facet: 'declared' as const,
      })) ?? []
    return [...graph.relations, ...declared, ...flow]
  }, [graph, declared, event])
  const optional = new Set<Relation>(declared.filter((e) => !e.required))
  const current = selection?.node_id ?? ''
  const adjacent = useMemo(() => neighbors(current, edges), [current, edges])
  const q = query.trim().toLowerCase()
  const deep = !!(q || kind || facet || mode !== 'all')
  const all = !scope || (!!q && global)
  const candidates = useMemo(
    () => (all ? graph.nodes : scopeNodes(index, scope, edges, deep)),
    [all, graph, scope, index, edges, deep],
  )
  const results = useMemo(
    () =>
      candidates.filter((n) => {
        const a = index.assets.get(n.node_id)
        return (
          (!q || index.search.get(n.node_id)?.includes(q)) &&
          (!kind || n.kind === kind) &&
          (!facet || n.facet === facet) &&
          (mode === 'all' || (a && a.link !== '-' && a.network === (mode === 'network')))
        )
      }),
    [candidates, q, kind, facet, index, mode],
  )
  useEffect(() => {
    if (relation && !edges.some((e) => e.kind === relation)) setRelation('')
  }, [edges, relation])
  const pages = Math.max(1, Math.ceil(results.length / pageSize))
  const offset = Math.min(page, pages - 1) * pageSize
  const visible = results.slice(offset, offset + pageSize)
  const layout = place(visible, all ? '' : scope, index)
  const fit =
    box.width && box.height ? Math.min((box.width - 4) / layout.width, (box.height - 4) / layout.height) : 1
  // Large technical pages are intentionally scrollable until Fit is requested.
  const zoom = manualZoom ?? Math.min(1, visible.length > 16 ? Math.max(0.85, fit) : fit)
  const hasResults = visible.length > 0
  useLayoutEffect(() => {
    const el = viewport.current
    if (!el) return
    function measure() {
      if (!el) return
      const { clientWidth: width, clientHeight: height } = el
      setBox((old) => (old.width === width && old.height === height ? old : { width, height }))
    }
    const observer = new ResizeObserver(measure)
    observer.observe(el)
    measure()
    return () => observer.disconnect()
  }, [hasResults])
  useLayoutEffect(() => {
    const el = viewport.current
    if (!el) {
      setFullyVisible(0)
      return
    }
    const count = () => {
      const frame = el.getBoundingClientRect()
      const nodes = Array.from(el.querySelectorAll('g[role=button] rect'))
      setFullyVisible(
        nodes.filter((node) => {
          const r = node.getBoundingClientRect()
          return (
            r.left >= frame.left &&
            r.right <= frame.left + el.clientWidth + 1 &&
            r.top >= frame.top &&
            r.bottom <= frame.top + el.clientHeight + 1
          )
        }).length,
      )
    }
    count()
    el.addEventListener('scroll', count)
    return () => el.removeEventListener('scroll', count)
  }, [zoom, box, scope, offset, visible.length, layout.width, layout.height, q, kind, facet, mode])
  const positions = new Map(layout.placed.map((p) => [p.node.node_id, p]))
  const shown = edges.filter(
    (e) => (!relation || e.kind === relation) && positions.has(e.source_id) && positions.has(e.target_id),
  )
  const path = index.path(scope)
  const here = index.assets.get(scope)
  const counts = (id: string) => index.children.get(id)?.length ?? 0
  function go(id: string, reset = false) {
    setScope(id)
    setPage(0)
    setQuery('')
    setKind('')
    setFacet('')
    setMode('all')
    setRelation('')
    if (!reset && scope === id && !deep && page === 0) return
    setZoom(null)
    requestAnimationFrame(() => {
      const el = viewport.current
      if (el) el.scrollTo(0, id && index.children.has(id) ? (el.scrollHeight - el.clientHeight) / 2 : 0)
    })
  }
  useLayoutEffect(() => {
    if (jump) go(jump.id)
  }, [jump])
  function open(n: GraphNode) {
    select(n)
    go(n.node_id)
    navigate('topology')
  }
  function options(values: string[]) {
    return [...new Set(values)].sort().map((v) => <option key={v}>{v}</option>)
  }
  function scale(factor: number) {
    const el = viewport.current
    if (!el) return
    const next = Math.max(0.08, Math.min(3, factor))
    const x = ((el.scrollLeft + el.clientWidth / 2) * next) / zoom,
      y = ((el.scrollTop + el.clientHeight / 2) * next) / zoom
    setZoom(next)
    requestAnimationFrame(() => el.scrollTo(x - el.clientWidth / 2, y - el.clientHeight / 2))
  }
  function center() {
    const el = viewport.current,
      p = positions.get(current)
    if (el)
      el.scrollTo(
        (p ? p.x + width / 2 : layout.width / 2) * zoom - el.clientWidth / 2,
        (p ? p.y + height / 2 : layout.height / 2) * zoom - el.clientHeight / 2,
      )
  }
  return (
    <div className="factory-view">
      <nav className="crumbs" aria-label={t('Factory breadcrumb', 'Fil d’Ariane usine')}>
        <button aria-pressed={!scope} onClick={() => go('')}>
          {t('Raw technical graph', 'Graphe technique brut')}
        </button>
        {index.root && !path.length && (
          <button onClick={() => go(index.root)}>{index.assets.get(index.root)?.name}</button>
        )}
        {path.map((a) => (
          <button
            key={a.id}
            aria-current={a.id === scope ? 'location' : undefined}
            onClick={() => open(index.byId.get(a.id)!)}
          >
            {a.name}
          </button>
        ))}
        {scope && !here && <strong>{scope}</strong>}
      </nav>
      <div className="editor-row filters">
        <label>
          {t('Filter topology', 'Filtrer la topologie')}
          <input
            type="search"
            placeholder={t('ID, vendor, model, serial…', 'ID, fabricant, modèle, série…')}
            value={query}
            onChange={(e) => {
              setQuery(e.target.value)
              setPage(0)
            }}
          />
        </label>
        <label>
          {t('Search in', 'Chercher dans')}
          <select
            aria-label={t('Search in', 'Chercher dans')}
            value={global ? 'global' : 'local'}
            onChange={(e) => {
              setGlobal(e.target.value === 'global')
              setPage(0)
            }}
          >
            <option value="global">{t('All nodes', 'Tous les nœuds')}</option>
            <option value="local">{t('Descendants', 'Descendants')}</option>
          </select>
        </label>
        <label>
          {t('Attachment filter', 'Filtre des raccordements')}
          <select
            aria-label={t('Attachment filter', 'Filtre des raccordements')}
            value={mode}
            onChange={(e) => {
              setMode(e.target.value)
              setPage(0)
            }}
          >
            <option value="all">{t('All', 'Tous')}</option>
            <option value="network">{t('IP network', 'Réseau IP')}</option>
            <option value="local">{t('Local / bus', 'Local / bus')}</option>
          </select>
        </label>
        <label>
          {t('Equipment', 'Équipement')}
          <select
            aria-label={t('Equipment', 'Équipement')}
            value={kind}
            onChange={(e) => {
              setKind(e.target.value)
              setPage(0)
            }}
          >
            <option value="">{t('All types', 'Tous types')}</option>
            {options(graph.nodes.map((n) => n.kind))}
          </select>
        </label>
        <label>
          {t('Node provenance', 'Provenance du nœud')}
          <select
            aria-label={t('Node provenance', 'Provenance du nœud')}
            value={facet}
            onChange={(e) => {
              setFacet(e.target.value)
              setPage(0)
            }}
          >
            <option value="">{t('All origins', 'Toutes origines')}</option>
            {options(graph.nodes.map((n) => n.facet))}
          </select>
        </label>
        <label>
          {t('Relation type', 'Type de relation')}
          <select
            aria-label={t('Relation type', 'Type de relation')}
            value={relation}
            onChange={(e) => setRelation(e.target.value)}
          >
            <option value="">{t('All links', 'Tous liens')}</option>
            {options(edges.map((e) => e.kind))}
          </select>
        </label>
        <button onClick={() => go(scope, true)}>{t('Reset filters', 'Réinitialiser')}</button>
      </div>
      <div className="counts" role="status">
        {graph.target} · {graph.nodes.length} {t('nodes', 'nœuds')} · {candidates.length}{' '}
        {t('in scope', 'dans le périmètre')} · {visible.length} {t('rendered', 'affichés')} · {fullyVisible}{' '}
        {t('fully in frame', 'entièrement cadrés')} · {graph.nodes.length - visible.length}{' '}
        {t('hidden', 'masqués')} ({graph.nodes.length - candidates.length}{' '}
        {t('outside scope', 'hors périmètre')}, {candidates.length - results.length}{' '}
        {t('filtered', 'filtrés')}, {results.length - visible.length} {t('other pages', 'autres pages')})
      </div>
      {index.root && (
        <small>
          {t(
            'Simulated equipment and addresses · modeled links · process and socket evidence separate',
            'Matériels et adresses simulés · raccordements modélisés · preuves des processus et sockets distinctes',
          )}
        </small>
      )}
      {pages > 1 && (
        <div className="editor-row">
          <button disabled={!offset} onClick={() => setPage(offset / pageSize - 1)}>
            {t('Previous', 'Précédent')}
          </button>
          {offset / pageSize + 1} / {pages}
          <button disabled={offset / pageSize + 1 === pages} onClick={() => setPage(offset / pageSize + 1)}>
            {t('Next', 'Suivant')}
          </button>
        </div>
      )}
      {q && (
        <div className="matches">
          {visible.map((n) => (
            <button key={n.node_id} onClick={() => open(n)}>
              {n.label} · {n.node_id} · {index.assets.get(n.node_id)?.serial}
            </button>
          ))}
        </div>
      )}
      <div className="editor-row controls">
        <button aria-label={t('Zoom out', 'Dézoomer')} onClick={() => scale(zoom / 1.2)}>
          −
        </button>
        <button onClick={() => scale(1)} title={t('Original scale', 'Échelle initiale')}>
          {Math.round(zoom * 100)}%
        </button>
        <button aria-label={t('Zoom in', 'Zoomer')} onClick={() => scale(zoom * 1.2)}>
          +
        </button>
        <button onClick={center}>{t('Center', 'Recentrer')}</button>
        <button
          onClick={() => {
            const el = viewport.current
            if (el)
              scale(Math.min((el.clientWidth - 4) / layout.width, (el.clientHeight - 4) / layout.height))
          }}
        >
          {t('Fit view', 'Ajuster')}
        </button>
        {selection && (
          <>
            <a className="inspect-link" href="#subjects">
              {t('Inspect', 'Inspecter')}
            </a>
            <button onClick={() => open(selection)}>{t('Focus selection', 'Isoler la sélection')}</button>
          </>
        )}
        {timing.trace && (
          <button
            aria-pressed={timing.overlay}
            onClick={() => {
              timing.setOverlay(!timing.overlay)
              if (relation === 'experimental_flow') setRelation('')
            }}
          >
            {timing.overlay
              ? t('Clear timing overlay', 'Effacer la superposition')
              : t('Show timing overlay', 'Afficher les délais')}
          </button>
        )}
      </div>
      {zoom < 0.72 && (
        <small className="fit-warning">
          {t(
            'Overview scale · Zoom in or focus a node to read details.',
            'Échelle réduite · Zoomez ou isolez un nœud pour lire les détails.',
          )}
        </small>
      )}
      {event && (
        <div className={'event ' + event.report.status}>
          <strong>
            {event.label} ·{' '}
            {event.report.status === 'miss'
              ? t('Global MISS', 'Échéance dépassée')
              : event.report.status === 'pass'
                ? 'Global PASS'
                : t('Indeterminate', 'Indéterminé')}
          </strong>{' '}
          <span>{globalDetails(event, t)}</span>
          <small>
            {t(
              '① first observed delay · ↓ downstream · ID match only',
              '① premier retard observé · ↓ aval · correspondance par ID uniquement',
            )}
          </small>
        </div>
      )}
      {!visible.length ? (
        <p>{t('No matching nodes. Reset the filters.', 'Aucun résultat. Réinitialisez les filtres.')}</p>
      ) : (
        <div
          className="canvas map"
          ref={viewport}
          tabIndex={0}
          role="region"
          aria-label={t('Scrollable topology', 'Topologie défilante')}
        >
          <svg
            viewBox={'0 0 ' + layout.width + ' ' + layout.height}
            width={layout.width * zoom}
            height={layout.height * zoom}
          >
            <defs>
              <marker
                id="arrow"
                markerUnits="userSpaceOnUse"
                viewBox="0 0 7 7"
                markerWidth="14"
                markerHeight="14"
                refX="6.8"
                refY="3"
                orient="auto"
              >
                <path d="M0 0 L6 3 L0 6 Z" fill="context-stroke" />
              </marker>
            </defs>
            {shown.map((e, i) => {
              const a = positions.get(e.source_id)!,
                b = positions.get(e.target_id)!
              const focus = current === e.source_id || current === e.target_id
              return (
                <path
                  key={i}
                  d={route(a, b, e.kind, layout.placed)}
                  stroke={color(e.kind)}
                  strokeDasharray={
                    optional.has(e)
                      ? '9 3 2 3'
                      : e.facet === 'inferred'
                        ? '3 4'
                        : e.kind === 'lab_contains'
                          ? '7 3'
                          : undefined
                  }
                  fill="none"
                  strokeWidth={focus ? 2.6 : 1.6}
                  opacity={positions.has(current) && !focus ? 0.26 : 1}
                  markerEnd="url(#arrow)"
                >
                  <title>
                    {e.source_id} → {e.target_id} · {e.kind} · {e.facet}{' '}
                    {e.kind === 'declared_dependency' &&
                      (optional.has(e) ? t('Optional', 'Facultative') : t('Required', 'Obligatoire'))}
                  </title>
                </path>
              )
            })}
            {layout.placed.map(({ node: n, x, y }) => {
              const id = n.node_id,
                a = index.assets.get(id),
                selected = current === id
              const accent = a?.network
                ? colors.lab_network_attachment
                : a && a.link !== '-'
                  ? colors.lab_local_attachment
                  : '#91bad9'
              const subtitle = a && a.link !== '-' ? a.link + ' · ' + a.kind : n.kind + ' · ' + n.facet
              return (
                <g
                  key={id}
                  role="button"
                  aria-label={n.label + ' · ' + id}
                  aria-pressed={selected}
                  onFocus={() => setFocused(id)}
                  onBlur={() => setFocused('')}
                  aria-describedby={event && focused === id ? 'stage-info' : undefined}
                  tabIndex={0}
                  transform={'translate(' + x + ',' + y + ')'}
                  opacity={positions.has(current) && !selected && !adjacent.has(id) ? 0.72 : 1}
                  onClick={() => select(n)}
                  onDoubleClick={() => open(n)}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter' || e.key === ' ') {
                      e.preventDefault()
                      select(n)
                    }
                  }}
                >
                  <title>
                    {n.label} · {id} · {n.facet} {event && stageDetails(event, id, t)}
                  </title>
                  <rect
                    width={width}
                    height={height}
                    rx="8"
                    fill={selected ? '#164456' : '#152838'}
                    stroke={selected ? '#c2fffa' : accent}
                    strokeWidth={selected ? 3 : 1}
                  />
                  <text x="10" y="21" fill="#f3f9ff" fontSize="13" fontWeight="600">
                    {clip(n.label)}
                  </text>
                  <text x="10" y="39" fill={accent} fontSize="12">
                    {clip(subtitle, 29)}
                  </text>
                  <text x="10" y="56" fill="#c0d0df" fontSize="11">
                    {clip(id, 31)}
                  </text>
                  <text
                    x="10"
                    y="74"
                    fill={event?.report.first_observed_delay === id ? '#ff9b96' : '#9dd8ea'}
                    fontSize="12"
                  >
                    {event
                      ? annotation(event, id, t)
                      : counts(id)
                        ? counts(id) === 1
                          ? t('1 child', '1 élément')
                          : counts(id) + ' ' + t('children', 'éléments')
                        : (a?.serial ?? '')}
                  </text>
                </g>
              )
            })}
          </svg>
          {event && focused && (
            <div role="tooltip" id="stage-info">
              {focused} · {annotation(event, focused, t)} {stageDetails(event, focused, t)}
            </div>
          )}
        </div>
      )}
      <div className="legend">
        {[...new Set(shown.map((e) => e.kind))].map((k) => (
          <span key={k} style={{ color: color(k) }}>
            → {k}{' '}
            {k === 'declared_dependency' &&
              t('(solid required, dash-dot optional)', '(trait obligatoire, tiret-point facultative)')}
          </span>
        ))}
      </div>
      <small>
        {t(
          'Dashed containment · dotted inference · arrows follow source → target. Select, then focus to explore.',
          'Tirets pour l’appartenance · pointillés pour les inférences · flèches source → cible. Sélectionnez puis isolez pour explorer.',
        )}
      </small>
      {index.root && (
        <section>
          <h3>
            {t('Industrial hierarchy', 'Hiérarchie industrielle')} · {index.assets.size}{' '}
            {t('declared records', 'éléments déclarés')}
          </h3>
          <p>
            {t(
              'One QNX guest hosts six logical systems in the industrial demo. Simulated equipment, serials, IP addresses and telemetry. Modeled interfaces. Process and socket observations are separate.',
              'La démonstration industrielle regroupe six systèmes logiques sur un seul invité QNX. Équipements, séries, adresses IP et télémétries simulés. Interfaces modélisées. Observations des processus et sockets distinctes.',
            )}
          </p>
          {here && (
            <div className="factory-current">
              {here.name}{' '}
              <button onClick={() => select(index.byId.get(scope)!)}>
                {t('Inspect / declare', 'Inspecter / déclarer')}
              </button>
            </div>
          )}
          {['structure', 'net', 'bus'].map((group, i) => {
            const items = visible.flatMap((n) => {
              const a = index.assets.get(n.node_id)
              return a &&
                a.id !== scope &&
                (deep || a.parent === scope || !scope) &&
                (a.link === '-' ? 'structure' : a.network ? 'net' : 'bus') === group
                ? [a]
                : []
            })
            return (
              items.length > 0 && (
                <section key={group} className={'factory-lane factory-lane-' + group}>
                  <h3>
                    {
                      [
                        t('Subgroups and machines', 'Sous-groupes et machines'),
                        t('Declared IP network attachments', 'Raccordements réseau IP déclarés'),
                        t(
                          'Local interfaces / fieldbus (no individual IP)',
                          'Interfaces locales / bus (sans IP individuelle)',
                        ),
                      ][i]
                    }{' '}
                    ({items.length})
                  </h3>
                  <div className="factory-grid">
                    {items.map((a) => (
                      <article key={a.id} className="factory-tile">
                        <strong>{a.name}</strong>
                        <small>
                          {a.id} · {a.kind}
                        </small>
                        {deep && (
                          <small>
                            {index
                              .path(a.id)
                              .slice(0, -1)
                              .map((p) => p.name)
                              .join(' / ')}
                          </small>
                        )}
                        <AssetInfo asset={a} t={t} />
                        <div>
                          <button onClick={() => select(index.byId.get(a.id)!)}>
                            {t('Select / declare', 'Sélectionner / déclarer')}
                          </button>
                          {counts(a.id) > 0 && (
                            <button onClick={() => open(index.byId.get(a.id)!)}>
                              {t('Open', 'Ouvrir')} ({counts(a.id)})
                            </button>
                          )}
                        </div>
                      </article>
                    ))}
                  </div>
                </section>
              )
            )
          })}
        </section>
      )}
    </div>
  )
}
