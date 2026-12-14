import { createContext, useContext } from 'react'
import type { GraphSnapshot } from './types'
import type { Translate } from './industrial'

export const Presentation = createContext(false)
export const usePresentation = () => useContext(Presentation)
export function PrivateError({ message, t }: { message: string; t: Translate }) {
  const presenting = usePresentation()
  return (
    <p role="alert">
      {presenting
        ? t(
            'Request failed. Exit presentation for diagnostics.',
            'Échec de la demande. Quittez la présentation pour afficher les détails.',
          )
        : message}
    </p>
  )
}

// Limit display of technical labels to the kind and stable ID. Keep the
// source, projection, lookups, exports and all authorization inputs intact.
export function presentationGraph(graph: GraphSnapshot, t: Translate): GraphSnapshot {
  const target = t('Industrial QNX target', 'Cible QNX industrielle')
  return {
    ...graph,
    target,
    nodes: graph.nodes.map((n) => {
      if (n.node_id === 'target' || n.label === graph.target) return { ...n, label: target }
      if (n.node_id.startsWith('lab:') && !privateText(n.label)) return n
      return { ...n, label: n.kind }
    }),
  }
}

export function privateText(text: string) {
  return /@|(?:^|[\s"'=:(])(?:\/[^\s/]|[A-Za-z]:\\)|\b127\.0\.0\.1\b/.test(text)
}
export function useDraft(value: string) {
  const hidden = usePresentation() && privateText(value)
  return { value: hidden ? '••••' : value, readOnly: hidden }
}
