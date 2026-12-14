// Read the saved session from disk. No browser, Studio request or guest contact.
import assert from 'node:assert/strict'
import { readFile, writeFile } from 'node:fs/promises'
import { join } from 'node:path'
import { sha } from './b3-replay.mjs'

export async function inspectExports(output, samples, inventoryDigest, oracleDigest) {
  const saved = file => readFile(join(output, file))
  assert.equal(sha(await saved('inventory.json')), inventoryDigest, 'inventory export')
  const ledger = await saved('imports.jsonl')
  const lines = ledger.toString('utf8').split('\n')
  assert.equal(lines.pop(), '', 'incomplete last import')
  assert.equal(lines.length, 22, 'incomplete import log')
  assert.equal(samples.length, 22)
  assert.equal(new Set(samples.map(s => s.file)).size, 22)
  const results = lines.map(line => JSON.parse(line))
  const screenshots = {}
  for (const [i, sample] of samples.entries()) {
    const row = results[i]
    const stem = sample.file.replace(/\.json$/, '')
    assert.equal(row.file, sample.file, 'import order')
    const original = await readFile(sample.path)
    const trace = JSON.parse(original)
    assert.equal(sha(original), sample.sha256, 'source trace changed')
    assert.equal(row.sha256, sample.sha256, 'logged trace hash')
    assert.equal(sha(await saved(stem + '.trace.json')), sample.sha256, 'saved trace hash')
    const identity = [trace.origin, trace.run_id, trace.correlation_id ?? '—', trace.clock_domain]
    assert.equal(row.identity, identity.join(' · '))
    assert.equal(row.control, !!sample.control)
    assert.equal(row.representative, !!sample.capture)
    const reportBytes = await saved(stem + '.report.json')
    assert.equal(sha(reportBytes), row.report_sha256, 'saved report hash')
    const report = JSON.parse(reportBytes)
    const expected = { ...sample.report, source_trace_sha256:sample.sha256 }
    if (sample.control) {
      assert.equal(report.status, 'indeterminate')
      assert.equal(report.global_ns, null)
      assert.equal(report.first_observed_delay, null)
      assert.deepEqual(report.stages, [])
      assert.equal(report.causality_proven, false)
      assert.equal(typeof report.reason, 'string')
      assert(report.reason.length > 0)
      expected.reason ??= report.reason
      assert.equal(row.verdict, 'Indeterminate — ' + report.reason)
    } else {
      const ms = ns => (ns / 1e6).toFixed(3) + ' ms'
      const outcome = expected.status === 'miss' ? 'missed' : 'met'
      assert.equal(row.verdict, trace.origin + ' · Global deadline ' + outcome + ' · ' +
        ms(expected.global_ns) + ' / ' + ms(expected.global_budget_ns))
    }
    assert.deepEqual(report, expected, 'saved report disagrees with expectation')
    const views = sample.control ? ['indeterminate'] : sample.capture ? ['trace', 'map'] : []
    for (const view of views) {
      const file = stem + '-' + view + '.png'
      const bytes = await saved(file)
      assert.equal(bytes.subarray(0, 8).toString('hex'), '89504e470d0a1a0a', file)
      assert.equal(bytes.readUInt32BE(16), 1910, file)
      assert.equal(bytes.readUInt32BE(20), 820, file)
      screenshots[file] = sha(bytes)
    }
  }
  assert.equal(results.filter(row => row.control).length, 2)
  assert.equal(results.filter(row => row.representative).length, 2)
  assert.equal(Object.keys(screenshots).length, 6)
  return { schema:'aegis.b3-ui-review/v1', inventory_sha256:inventoryDigest,
    oracle_sha256:oracleDigest, imports_sha256:sha(ledger), results, screenshots }
}

export async function finalize(output, samples, inventoryDigest, oracleDigest, browser) {
  const record = await inspectExports(output, samples, inventoryDigest, oracleDigest)
  await writeFile(join(output, 'complete.json'), JSON.stringify({ browser, ...record }, null, 2),
    {flag:'wx'})
}

export async function verifySaved(output, samples, inventoryDigest, oracleDigest) {
  const bytes = await readFile(join(output, 'complete.json'))
  const { browser, ...saved } = JSON.parse(bytes)
  assert.equal(typeof browser, 'string')
  assert(browser.length > 0)
  assert.deepEqual(saved, await inspectExports(output, samples, inventoryDigest, oracleDigest))
  return sha(bytes)
}
