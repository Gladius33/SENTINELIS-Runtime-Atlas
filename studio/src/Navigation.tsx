import { useLayoutEffect, useState } from 'react'
import type { Translate } from './industrial'
// Use a single navigation event for anchors, compact navigation and map jumps.
// Scroll after React has committed the destination, never on a delayed timer.
export function navigate(id: string) {
  if (location.hash !== '#' + id) history.pushState(null, '', '#' + id)
  window.dispatchEvent(new Event('studio:navigate'))
}
export default function Navigation({
  t,
  lang,
  toggle,
  loaded,
  presenting,
  togglePresentation,
}: {
  t: Translate
  lang: string
  toggle: () => void
  loaded: boolean
  presenting: boolean
  togglePresentation: () => void
}) {
  const [request, setRequest] = useState(() => ({ id: location.hash.slice(1) }))
  const active = request.id || 'discover'
  useLayoutEffect(() => {
    document.documentElement.lang = lang
  }, [lang])
  useLayoutEffect(() => {
    function sync() {
      setRequest({ id: location.hash.slice(1) })
    }
    window.addEventListener('hashchange', sync)
    window.addEventListener('studio:navigate', sync)
    return () => {
      window.removeEventListener('hashchange', sync)
      window.removeEventListener('studio:navigate', sync)
    }
  }, [])
  useLayoutEffect(() => {
    if (!request.id) return
    let element = document.getElementById(request.id)
    if (!element && ['topology', 'subjects'].includes(request.id)) {
      history.replaceState(null, '', '#inventory')
      setRequest({ id: 'inventory' })
      return
    }
    if (!element) return
    if (element instanceof HTMLDetailsElement) element.open = true
    element.tabIndex = -1
    element.focus({ preventScroll: true })
    element.scrollIntoView({ block: 'start', behavior: 'instant' })
    // Keep the map in the browser viewport as well as inside its own frame.
    // Only adjust on a navigation request, never on a selection or manual pan.
    const map = element.querySelector('.map')
    if (request.id === 'topology' && map) {
      const overflow = map.getBoundingClientRect().bottom + 10 - window.innerHeight
      if (overflow > 0) window.scrollBy({ top: overflow, behavior: 'instant' })
    }
  }, [request])
  const links = [
    ['discover', t('Discover', 'Découverte')],
    ['inventory', t('Inventory', 'Inventaire')],
    ['topology', t('Topology', 'Topologie')],
    ['deadline-inspector', 'Deadline Inspector'],
    ['subjects', t('Subjects & dependencies', 'Sujets et dépendances')],
    ['workflow', t('Workflows', 'Workflows')],
    ['threats', t('Threats', 'Menaces')],
    ['policy', t('QNX policy', 'Politique QNX')],
    ['verify', t('Verification', 'Vérification')],
    ['audits', t('Custom audits', 'Audits personnalisés')],
    ['evidence', t('Evidence & deployment', 'Preuves et déploiement')],
  ]
  return (
    <header className="topbar">
      <a
        className="brand"
        href="#discover"
        onClick={(e) => {
          e.preventDefault()
          navigate('discover')
        }}
      >
        <span>SENTINELIS Runtime Atlas</span>
      </a>
      <nav aria-label={t('Workspaces', 'Espaces de travail')}>
        {links.map(([id, label]) => (
          <a
            key={id}
            href={'#' + (!loaded && ['topology', 'subjects'].includes(id) ? 'inventory' : id)}
            aria-current={active === id ? 'location' : undefined}
            onClick={(e) => {
              if (e.ctrlKey || e.shiftKey || e.altKey || e.metaKey) return
              e.preventDefault()
              navigate(e.currentTarget.hash.slice(1))
            }}
          >
            {label}
          </a>
        ))}
      </nav>
      <select
        aria-label={t('Jump to workspace', 'Accès direct')}
        value=""
        onChange={(e) => {
          navigate(e.target.value)
        }}
      >
        <option value="">{t('Go to', 'Aller à')}</option>
        {links.map(([id, label]) => (
          <option key={id} value={id}>
            {label}
          </option>
        ))}
      </select>
      <button className="presentation" aria-pressed={presenting} onClick={togglePresentation}>
        {t('Presentation', 'Présentation')} {presenting ? '●' : '○'}
      </button>
      <button onClick={toggle}>{lang === 'en' ? 'FR' : 'EN'}</button>
    </header>
  )
}
