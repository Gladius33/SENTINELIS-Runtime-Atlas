import { PrivateError, useDraft } from './presentation'
import { useState } from 'react'
import { topologyRequest } from './TopologyPanel'
import { download as saveFile } from './download'
import LanguageEditor from './LanguageEditor'
import PolicyStudio from './PolicyStudio'
type Subject = { id: string; kind: string; attributes: Record<string, string> }
type Attempt = {
  task: string
  subject: string
  attempt: number
  start_ms: number
  end_ms: number
  status: string
  semantic: string
  reason: string
  evidence_sha256: string
}
type Final = { task: string; subject: string; disposition: string; record: Attempt | null }
type Report = {
  source_snapshot_sha256: string | null
  mode: string
  run_id: string
  virtual_elapsed_ms: number
  peak_parallelism: number
  workflow_sha256: string
  report_sha256: string
  attempts: Attempt[]
  finals: Final[]
  events: {
    sequence: number
    time_ms: number
    event: string
    task: string
    subject: string
    attempt: number
  }[]
}
const demo = {
  schema: 'aegis.workflow/v1',
  run_id: 'industrial-demo',
  parallelism: 2,
  subjects: [
    { id: 'robot_a', kind: 'robot', attributes: { integrity: 'ok' } },
    { id: 'robot_b', kind: 'robot', attributes: { integrity: 'ok' } },
    { id: 'robot_c', kind: 'robot', attributes: { integrity: 'unknown' } },
  ],
  tasks: [
    {
      id: 'inspect',
      selector: { type: 'all' },
      action: {
        type: 'simulate',
        default: { status: 'success', semantic: 'positive', duration_ms: 4 },
        overrides: {
          robot_b: [{ status: 'success', semantic: 'positive', duration_ms: 40 }],
          robot_c: [
            { status: 'failed', semantic: 'unknown', duration_ms: 1 },
            { status: 'timeout', semantic: 'unknown', duration_ms: 5 },
          ],
        },
      },
      timeout_ms: 50,
      retries: 1,
    },
    {
      id: 'authorize_preview',
      selector: { type: 'all' },
      after: [{ task: 'inspect', status: 'success', semantic: 'positive' }],
      condition: { attribute: 'integrity', equals: 'ok' },
      action: { type: 'noop', duration_ms: 1 },
      timeout_ms: 5,
    },
    {
      id: 'isolate_preview',
      selector: { type: 'all' },
      after: [{ task: 'inspect', status: 'timeout' }],
      action: { type: 'noop', duration_ms: 1 },
      timeout_ms: 5,
    },
  ],
}
export default function WorkflowLab({
  lang,
  subjects,
  digest,
}: {
  lang: 'en' | 'fr'
  subjects: Subject[]
  digest: string | null
}) {
  const t = (en: string, fr: string) => (lang === 'en' ? en : fr)
  const [code, setCode] = useState(JSON.stringify(demo, null, 2)),
    [report, setReport] = useState<Report | null>(null),
    [busy, setBusy] = useState(false),
    [error, setError] = useState(''),
    [filter, setFilter] = useState('')
  function edit(v: string) {
    setCode(v)
    setReport(null)
    setError('')
  }
  function fromSubjects() {
    edit(
      JSON.stringify(
        {
          schema: 'aegis.workflow/v1',
          run_id: 'declared-subjects-preview',
          source_snapshot_sha256: digest,
          parallelism: 2,
          subjects,
          tasks: [
            {
              id: 'inspect',
              selector: { type: 'all' },
              action: { type: 'check', attribute: 'criticality', equals: 'critical', duration_ms: 1 },
              timeout_ms: 10,
            },
            {
              id: 'followup_preview',
              selector: { type: 'all' },
              after: [{ task: 'inspect', status: 'success', semantic: 'positive' }],
              action: { type: 'noop', duration_ms: 1 },
              timeout_ms: 10,
            },
          ],
        },
        null,
        2,
      ),
    )
  }
  async function run() {
    setBusy(true)
    setError('')
    setReport(null)
    try {
      const workflow = JSON.parse(code)
      setReport(await topologyRequest<Report>('/api/workflow/simulate', { workflow }))
    } catch (e) {
      setError(String(e))
    } finally {
      setBusy(false)
    }
  }
  function download() {
    if (!report) return
    const u = URL.createObjectURL(new Blob([JSON.stringify(report, null, 2)], { type: 'application/json' }))
    const a = document.createElement('a')
    a.href = u
    a.download = 'aegis-workflow-report.json'
    a.click()
    URL.revokeObjectURL(u)
  }
  let link: string | null = null
  try {
    const id = JSON.parse(code)?.source_snapshot_sha256
    if (typeof id === 'string') link = id
  } catch {
    /* incomplete editor draft */
  }
  const finals =
    report?.finals.filter(
      (f) =>
        !filter ||
        [f.subject, f.task, f.disposition, f.record?.status ?? '', f.record?.semantic ?? ''].some((v) =>
          v.includes(filter),
        ),
    ) ?? []
  const draftProps = useDraft(code)
  return (
    <section className="discover-panel">
      <h2>{t('Subject workflow lab', 'Laboratoire de workflows par sujet')}</h2>
      <p>
        {t(
          'Virtual simulation only: no SSH, actuator, real-time scheduling or physical authorization.',
          'Simulation virtuelle uniquement : aucun SSH, actionneur, ordonnancement temps réel ni autorisation physique.',
        )}
      </p>
      <LanguageEditor code={code} onCode={edit} lang={lang} disabled={busy} />
      <fieldset disabled={busy}>
        <button onClick={() => edit(JSON.stringify(demo, null, 2))}>
          {t('Load demo workflow', 'Charger le workflow de démonstration')}
        </button>{' '}
        <button disabled={!subjects.length} onClick={fromSubjects}>
          {t('Use declared subjects', 'Utiliser les sujets déclarés')}
        </button>
        <label>
          {t('Import workflow JSON', 'Importer un workflow JSON')}
          <input
            type="file"
            accept=".json,application/json"
            onChange={(e) => {
              const f = e.target.files?.[0]
              if (f) {
                if (f.size > 1048576) {
                  setError('File too large')
                  return
                }
                void f
                  .text()
                  .then(edit)
                  .catch((e) => setError(String(e)))
              }
            }}
          />
        </label>
        <textarea
          aria-label={t('Workflow JSON', 'Workflow JSON')}
          rows={12}
          {...draftProps}
          onChange={(e) => edit(e.target.value)}
        />
        <p>
          <code>
            {t('Snapshot reference', 'Référence de l’instantané')} ·{' '}
            {link ?? t('Unavailable', 'Indisponible')}
          </code>
        </p>
        {link && link !== digest && (
          <p role="status">
            {t(
              'Different or unavailable snapshot. This workflow and its results may be stale.',
              'Instantané différent ou indisponible. Ce workflow et ses résultats peuvent être obsolètes.',
            )}
          </p>
        )}
        <button onClick={() => saveFile('workflow.json', code)}>
          {t('Export workflow JSON', 'Exporter le JSON du workflow')}
        </button>
        <button onClick={() => void run()}>{t('Simulate workflow', 'Simuler le workflow')}</button>
      </fieldset>
      {busy && <p role="status">{t('Simulating…', 'Simulation…')}</p>}
      {error && <PrivateError message={error} t={t} />}
      {report && (
        <div>
          <h3>{t('Simulation report', 'Rapport de simulation')}</h3>
          <p>
            {report.virtual_elapsed_ms} ms {t('virtual', 'virtuelles')} · {report.peak_parallelism}{' '}
            {t('peak virtual concurrency', 'concurrence virtuelle maximale')} · {report.attempts.length}{' '}
            {t('attempts', 'tentatives')}
          </p>
          <button onClick={download}>{t('Export workflow report', 'Exporter le rapport de workflow')}</button>
          <p>
            <code>
              {t('Source snapshot', 'Instantané source')} · {report.source_snapshot_sha256 ?? '—'}
            </code>
          </p>
          <p>
            <code>
              {t('Simulation report', 'Rapport de simulation')} SHA-256: {report.report_sha256}
            </code>
          </p>
          <label>
            {t('Filter outcomes', 'Filtrer les résultats')}
            <input value={filter} onChange={(e) => setFilter(e.target.value)} />
          </label>
          <div className="workflow-table">
            <table>
              <thead>
                <tr>
                  <th>{t('Task', 'Tâche')}</th>
                  <th>{t('Subject', 'Sujet')}</th>
                  <th>Disposition</th>
                  <th>{t('Virtual duration', 'Durée virtuelle')}</th>
                  <th>{t('Status', 'État')}</th>
                  <th>{t('Semantic', 'Sémantique')}</th>
                  <th>{t('Attempt', 'Tentative')}</th>
                </tr>
              </thead>
              <tbody>
                {finals.map((f) => (
                  <tr key={f.task + '|' + f.subject}>
                    <td>{f.task}</td>
                    <td>{f.subject}</td>
                    <td>
                      <span className={'chip ' + f.disposition}>{f.disposition}</span>
                    </td>
                    <td>{f.record ? f.record.end_ms - f.record.start_ms + ' ms' : '—'}</td>
                    <td>{f.record?.status ?? '—'}</td>
                    <td>{f.record?.semantic ?? '—'}</td>
                    <td>{f.record?.attempt ?? '—'}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          <details>
            <summary>{t('Attempt history', 'Historique des tentatives')}</summary>
            <div className="diff-list">
              {report.attempts.map((a) => (
                <p key={a.task + '|' + a.subject + '|' + a.attempt}>
                  {a.task} · {a.subject} · #{a.attempt} · {a.start_ms}–{a.end_ms} ms · {a.status}/{a.semantic}{' '}
                  · {a.reason}
                  <br />
                  <code>{a.evidence_sha256}</code>
                </p>
              ))}
            </div>
          </details>
          <details>
            <summary>{t('Event journal', 'Journal des événements')}</summary>
            <div className="diff-list">
              {report.events.map((e) => (
                <p key={e.sequence}>
                  #{e.sequence} · {e.time_ms} ms · {e.event} · {e.task} / {e.subject} / {e.attempt}
                </p>
              ))}
            </div>
          </details>
        </div>
      )}
      <PolicyStudio digest={digest} lang={lang} subjects={subjects} />
    </section>
  )
}
