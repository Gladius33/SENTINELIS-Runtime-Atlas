import { warning } from './warnings'
import { PrivateError, usePresentation } from './presentation'
import { useState } from 'react'
import type { GraphSnapshot } from './types'
type Coverage = {
  probes: number
  successful: number
  unavailable: string[]
  process_rows: number
  warnings: string[]
  completeness: string
}
type Connection = { target: string; port: number; identity: string; timeout: number }
type Review = {
  ticket: string
  sha256: string
  connection: Connection
  expires_seconds: number
  script: string
}
type ScriptResult = {
  sha256: string
  exit_code: number
  stdout: string
  stderr: string
  effect: string
  warning: string
}
async function post<T>(path: string, body: unknown): Promise<T> {
  const session = await fetch('/api/session', { cache: 'no-store' })
  if (!session.ok) throw Error('Local Studio service required')
  const { token } = await session.json()
  if (typeof token !== 'string') throw Error('Invalid local session')
  const r = await fetch(path, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', 'X-Aegis-Token': token },
    body: JSON.stringify(body),
  })
  const result = await r.json()
  if (!r.ok) throw Error(result.error ?? 'Request failed')
  return result as T
}
export default function DiscoverPanel({
  onSnapshot,
  lang,
}: {
  onSnapshot: (s: GraphSnapshot) => Promise<boolean>
  lang: 'en' | 'fr'
}) {
  const t = (en: string, fr: string) => (lang === 'en' ? en : fr)
  const presenting = usePresentation()
  const [cfg, setCfg] = useState<Connection>({ target: '', port: 22, identity: '', timeout: 60 })
  const [profile, setProfile] = useState('quick'),
    [busy, setBusy] = useState(false),
    [error, setError] = useState(''),
    [coverage, setCoverage] = useState<Coverage | null>(null),
    [script, setScript] = useState(''),
    [review, setReview] = useState<Review | null>(null),
    [result, setResult] = useState<ScriptResult | null>(null),
    [approve, setApprove] = useState(false)
  function reset() {
    setReview(null)
    setApprove(false)
    setResult(null)
  }
  function edit<K extends keyof Connection>(k: K, v: Connection[K]) {
    setCfg((c) => ({ ...c, [k]: v }))
    reset()
    setCoverage(null)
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
  return (
    <section className="discover-panel">
      <h2>{t('Connect and discover', 'Connexion et découverte')}</h2>
      <p>
        {t(
          'Authorized QNX 8 lab only. Verify SSH host key beforehand. Inventory can be partial. No agent installation.',
          'Laboratoire QNX 8 autorisé uniquement. Vérifiez la clé hôte SSH au préalable. Inventaire potentiellement partiel, sans agent.',
        )}
      </p>
      <fieldset disabled={busy}>
        <div className="connection-grid">
          {presenting ? (
            <p>
              {cfg.target
                ? t('QNX lab target ready', 'Cible QNX prête')
                : t(
                    'Configure the target before presenting or import a saved inventory.',
                    'Configurez la cible avant la présentation ou importez un inventaire.',
                  )}
            </p>
          ) : (
            <>
              <label>
                SSH user@host
                <input
                  value={cfg.target}
                  onChange={(e) => edit('target', e.target.value)}
                  placeholder="user@lab.example"
                />
              </label>
              <label>
                Port
                <input
                  type="number"
                  min={1}
                  max={65535}
                  value={cfg.port}
                  onChange={(e) => edit('port', Number(e.target.value))}
                />
              </label>
              <label>
                {t('Local SSH key path (optional)', 'Chemin de clé SSH locale (facultatif)')}
                <input
                  value={cfg.identity}
                  onChange={(e) => edit('identity', e.target.value)}
                  autoComplete="off"
                />
              </label>
            </>
          )}
          <label>
            {t('Timeout (seconds)', 'Délai (secondes)')}
            <input
              type="number"
              min={1}
              max={120}
              value={cfg.timeout}
              onChange={(e) => edit('timeout', Number(e.target.value))}
            />
          </label>
          <label>
            {t('Profile', 'Profil')}
            <select
              aria-label={t('Profile', 'Profil')}
              value={profile}
              onChange={(e) => {
                setProfile(e.target.value)
                setCoverage(null)
              }}
            >
              {['quick', 'standard', 'deep', 'industrial', 'medical', 'comprehensive'].map((p) => (
                <option key={p}>{p}</option>
              ))}
            </select>
          </label>
        </div>
        <button
          disabled={!cfg.target.trim()}
          onClick={() =>
            void run(async () => {
              setCoverage(null)
              const r = await post<{ snapshot: GraphSnapshot; coverage: Coverage }>('/api/discover', {
                connection: cfg,
                profile,
              })
              if (await onSnapshot(r.snapshot)) setCoverage(r.coverage)
            })
          }
        >
          {t('Discover QNX', 'Découvrir QNX')}
        </button>
        {coverage && (
          <div>
            <p>
              {coverage.successful}/{coverage.probes} {t('probes completed', 'collectes terminées')} ·{' '}
              {coverage.process_rows} {t('process rows', 'processus')}
            </p>
            <p>{t('Completeness: unknown', 'Exhaustivité : inconnue')}</p>
            <ul>{!presenting && coverage.warnings.map((w) => <li key={w}>{warning(w, t)}</li>)}</ul>
            {coverage.unavailable.length > 0 && (
              <p>
                {t('Unavailable', 'Indisponible')}: {coverage.unavailable.join(', ')}
              </p>
            )}
          </div>
        )}
        <details id="audits">
          <summary>
            {t('Custom scripts — explicit review', 'Scripts personnalisés — autorisation explicite')}
          </summary>
          {presenting ? (
            <p>
              {t(
                'Exit presentation to review exact scripts and targets.',
                'Quittez la présentation pour vérifier les scripts et leurs cibles.',
              )}
            </p>
          ) : (
            <>
              <p>
                {t(
                  'Scripts may modify the target with the SSH account’s existing rights. Use only your lab. No automatic elevation or execution.',
                  'Les scripts peuvent modifier la cible avec les droits du compte SSH. Laboratoire uniquement. Aucune élévation ni exécution automatique.',
                )}
              </p>
              <label>
                {t('Import script', 'Importer un script')}
                <input
                  type="file"
                  accept=".sh,text/plain"
                  onChange={(e) => {
                    const f = e.target.files?.[0]
                    if (f) {
                      if (f.size > 65536) {
                        setError('Script too large')
                        return
                      }
                      reset()
                      setBusy(true)
                      void f
                        .text()
                        .then((v) => {
                          setScript(v)
                          reset()
                        })
                        .catch((e) => setError(String(e)))
                        .finally(() => setBusy(false))
                    }
                  }}
                />
              </label>
              <textarea
                aria-label={t('Audit script', 'Script d’audit')}
                rows={8}
                value={script}
                onChange={(e) => {
                  setScript(e.target.value)
                  reset()
                }}
                placeholder="#!/bin/sh"
              />
              <button
                disabled={!cfg.target.trim() || !script.trim()}
                onClick={() =>
                  void run(async () => {
                    reset()
                    setReview(await post<Review>('/api/script/review', { connection: cfg, script }))
                  })
                }
              >
                {t('Review exact script', 'Vérifier le script exact')}
              </button>
              {review && (
                <div className="review">
                  <p>
                    {review.connection.target}:{review.connection.port} · {review.connection.timeout}s ·{' '}
                    {t('approval valid 120 seconds', 'autorisation valable 120 secondes')}
                  </p>
                  <p>
                    SHA-256: <code>{review.sha256}</code>
                  </p>
                  <pre>{review.script}</pre>
                  <label>
                    <input type="checkbox" checked={approve} onChange={(e) => setApprove(e.target.checked)} />
                    {t(
                      'I authorize this exact script on this lab target.',
                      'J’autorise ce script exact sur cette cible de laboratoire.',
                    )}
                  </label>
                  <button
                    disabled={!approve}
                    onClick={() =>
                      void run(async () => {
                        const ticket = review.ticket
                        reset()
                        setResult(await post<ScriptResult>('/api/script/run', { ticket, approve: true }))
                      })
                    }
                  >
                    {t('Execute once', 'Exécuter une fois')}
                  </button>
                </div>
              )}
              {result && (
                <div>
                  <p>
                    SHA-256: {result.sha256} · Exit: {result.exit_code} ·{' '}
                    {t('Effect unknown', 'Effet inconnu')}
                  </p>
                  <p>{result.warning}</p>
                  <h4>stdout</h4>
                  <pre>{result.stdout}</pre>
                  <h4>stderr</h4>
                  <pre>{result.stderr}</pre>
                </div>
              )}
            </>
          )}
        </details>
      </fieldset>
      {busy && <p role="status">{t('Operation running…', 'Opération en cours…')}</p>}
      {error && <PrivateError message={error} t={t} />}
    </section>
  )
}
