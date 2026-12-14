import { useRef, useState } from 'react'
import { analyzeChain, chainFixture, type Report } from './chain-analysis.mjs'
import { navigate } from './Navigation'
import { sha256 } from './snapshot.mjs'
import type { Translate } from './industrial'

export type EventTrace = {
  report: Report
  bytes: ArrayBuffer
  digest: string
  ids: string[]
  label: string
  sample?: string
  imported: boolean
}
function field(v: unknown) {
  return typeof v === 'string' && /^[\w.:-]{1,128}$/.test(v) ? v : '—'
}
export async function readTrace(value: File | string): Promise<EventTrace> {
  const imported = typeof value !== 'string'
  if (imported && value.size > 1048576) throw Error('1 MiB')
  const bytes = imported
    ? await value.arrayBuffer()
    : new TextEncoder().encode(JSON.stringify(chainFixture(value))).buffer
  const input = JSON.parse(new TextDecoder('utf-8', { fatal: true }).decode(bytes))
  if (input?.schema !== 'qnx.chain-trace/v1') throw Error('Expected qnx.chain-trace/v1')
  const report = analyzeChain(input)
  const ids: string[] =
    input?.schema === 'qnx.chain-trace/v1' && Array.isArray(input.stages) && input.stages.length === 3
      ? input.stages
          .map((s: { node_id?: unknown } | null) => field(s?.node_id))
          .filter((id: string) => id !== '—')
      : []
  const label = [input?.origin, input?.run_id, input?.correlation_id, input?.clock_domain]
    .map(field)
    .join(' · ')
  return {
    report,
    bytes,
    digest: await sha256(bytes),
    ids,
    label,
    imported,
    sample: imported ? undefined : value,
  }
}
export function useTiming() {
  // The committed trace is a single unit. A queued click from an older
  // render must never project a replacement event (even with the same run ID).
  const [selection, setSelection] = useState<
    | { phase: 'empty' }
    | { phase: 'loading'; name: string }
    | { phase: 'error'; message: string }
    | { phase: 'ready'; event: EventTrace; request: number; overlay: boolean }
  >({ phase: 'empty' })
  const [open, setOpen] = useState(false),
    [view, setView] = useState('workbench.html')
  const sequence = useRef(0)
  const trace = selection.phase === 'ready' ? selection.event : null
  const overlay = selection.phase === 'ready' && selection.overlay
  const busy = selection.phase === 'loading'
  const error = selection.phase === 'error' ? selection.message : ''
  const pending = selection.phase === 'loading' ? selection.name : ''
  async function load(value: File | string) {
    const request = ++sequence.current
    setSelection({
      phase: 'loading',
      name: typeof value === 'string' ? 'fixture-' + value : 'qnx.chain-trace/v1',
    })
    try {
      const event = await readTrace(value)
      if (request === sequence.current) setSelection({ phase: 'ready', event, request, overlay: false })
    } catch (e) {
      if (request === sequence.current) setSelection({ phase: 'error', message: String(e) })
    }
  }
  function setOverlay(enabled: boolean) {
    if (selection.phase !== 'ready' || sequence.current !== selection.request) return false
    setSelection((current) =>
      current.phase === 'ready' && current.request === selection.request
        ? { ...current, overlay: enabled }
        : current,
    )
    return true
  }
  function project(event: EventTrace, id: string) {
    return trace === event && event.ids.includes(id) && setOverlay(true)
  }
  function showTrace() {
    setOpen(true)
    setView('contextual')
    if (!trace && !busy && !error) void load('baseline')
    navigate('deadline-inspector')
  }
  return {
    trace,
    overlay,
    pending,
    project,
    setOverlay,
    load,
    error,
    busy,
    showTrace,
    open,
    setOpen,
    view,
    setView,
  }
}
export type Timing = ReturnType<typeof useTiming>
export function annotation(event: EventTrace, id: string, t: Translate) {
  const { report } = event
  const s = report.stages.find((stage) => stage.node_id === id)
  if (!s)
    return event.ids.includes(id)
      ? '? ' + t('Insufficient data', 'Données insuffisantes')
      : '— ' + t('No measurement', 'Sans mesure')
  return [
    s.local_status === 'late' ? '! ' + t('Local late', 'Retard local') : '✓ ' + t('Local OK', 'Local OK'),
    s.publication_late ? '↑ ' + t('Late pub.', 'Pub. tard.') : '',
    report.first_observed_delay === id ? '①' : '',
    s.downstream_of_observed_delay ? '↓ ' + t('Downstream', 'Aval') : '',
  ]
    .filter(Boolean)
    .join(' ')
}

export const ms = (n: number) => (n / 1e6).toFixed(3) + ' ms'
export function globalDetails({ report }: EventTrace, t: Translate) {
  if (report.global_ns === null || report.global_budget_ns === undefined) return ''
  return [
    t('Delay / deadline', 'Délai / échéance') +
      ' ' +
      ms(report.global_ns) +
      ' / ' +
      ms(report.global_budget_ns),
    report.global_overrun_ns ? t('Overrun', 'Dépassement') + ' ' + ms(report.global_overrun_ns) : '',
  ]
    .filter(Boolean)
    .join(' · ')
}
export function stageDetails(event: EventTrace, id: string, t: Translate) {
  const stage = event.report.stages.find((s) => s.node_id === id)
  if (!stage) return ''
  return [
    t('Local / budget', 'Local / budget') + ' ' + ms(stage.local_ns) + ' / ' + ms(stage.budget_ns),
    stage.publication_ns !== null ? t('Publication', 'Publication') + ' ' + ms(stage.publication_ns) : '',
    t('Transfer or wait', 'Transfert ou attente') + ' ' + ms(stage.transfer_or_release_ns),
    event.report.first_observed_delay === id ? t('First observed delay', 'Premier retard observé') : '',
  ]
    .filter(Boolean)
    .join(' · ')
}
