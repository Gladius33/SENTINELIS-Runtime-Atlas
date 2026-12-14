import { useState } from 'react'
import { navigate } from './Navigation'
import type { Timing } from './timing'
import ChainTiming from './ChainTiming'
import type { GraphSnapshot, Relation } from './types'
export default function DeadlineInspector({
  lang,
  graph,
  declared,
  timing,
  locate,
}: {
  timing: Timing
  locate: (id: string) => void
  lang: 'en' | 'fr'
  graph: GraphSnapshot | null
  declared: Relation[]
}) {
  const t = (en: string, fr: string) => (lang === 'en' ? en : fr)
  const { open, setOpen, view, setView, showTrace } = timing
  const [visited, setVisited] = useState<string[]>([])
  function visit(page: string) {
    if (page === 'contextual') return showTrace()
    if (!visited.includes(page)) setVisited([...visited, page])
    setView(page)
    navigate('deadline-inspector')
  }
  const tabs = [
    ['workbench.html', t('Timeline and comparison', 'Chronologie et comparaison')],
    ['compare-viewer.html', t('Before / after', 'Avant / après')],
    ['cycle-viewer.html', t('Single-run evidence', 'Preuves par cycle')],
    ['index.html', t('IPC explorer', 'Explorateur IPC')],
    ['contextual', t('End-to-end timing', 'Délais de bout en bout')],
  ]
  return (
    <section id="deadline-inspector" className="discover-panel">
      <h2>Deadline Inspector</h2>
      <p>
        {t(
          'Integrated QNX timing workbench. Curated real 4+4 QNX IPC cycles are bundled; chain fixtures are synthetic until a measured trace is imported. Local analysis only.',
          'Atelier temporel QNX intégré. Les 4+4 cycles IPC QNX réels sélectionnés sont inclus ; les traces de chaîne sont synthétiques jusqu’à import d’une mesure. Analyse locale uniquement.',
        )}
      </p>
      <button
        aria-expanded={open}
        onClick={() => {
          if (!open && !visited.length) setVisited(['workbench.html'])
          setOpen(!open)
        }}
      >
        {open
          ? t('Close timing workbench', 'Fermer l’atelier temporel')
          : t('Open timing workbench', 'Ouvrir l’atelier temporel')}
      </button>
      <div hidden={!open}>
        <nav
          aria-label={t('Timing views', 'Vues temporelles')}
          style={{ display: 'flex', flexWrap: 'wrap', gap: 8, margin: '12px 0' }}
        >
          {tabs.map(([page, label]) => (
            <button key={page} aria-pressed={view === page} onClick={() => visit(page)}>
              {label}
            </button>
          ))}
        </nav>
        {view === 'contextual' ? (
          <ChainTiming timing={timing} locate={locate} graph={graph} t={t} declared={declared} />
        ) : null}
        {visited.map((page) => (
          <div hidden={page !== view} key={page}>
            <iframe
              title={page === view ? 'Deadline Inspector workbench' : 'Deadline Inspector · ' + page}
              sandbox="allow-scripts allow-downloads"
              src={'/deadline-inspector/' + page}
              style={{
                width: '100%',
                height: 'clamp(420px,calc(100vh - 220px),950px)',
                border: '1px solid #456278',
                borderRadius: 8,
              }}
            />
            <p>
              {t(
                'The embedded workbench runs in an isolated frame; it cannot access Studio session state or activate policies.',
                'L’atelier embarqué s’exécute dans un cadre isolé ; il ne peut accéder à la session Studio ni activer de politiques.',
              )}
            </p>
          </div>
        ))}
      </div>
    </section>
  )
}
