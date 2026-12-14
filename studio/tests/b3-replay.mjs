// File inputs, rendered text and real downloads only. No script execution or discovery.
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFile } from 'node:fs/promises'
import { join } from 'node:path'

export const sha = bytes => createHash('sha256').update(bytes).digest('hex')
const ms = n => (n / 1e6).toFixed(3) + ' ms'

export async function replay(page, base, inventory, samples, output, record) {
  const button = name => page.getByRole('button', { name, exact: true })
  const click = name => button(name).click()
  const label = name => page.getByLabel(name, { exact: true })
  const chain = page.locator('#chain-timing')
  const map = page.locator('.map')
  const event = page.locator('.factory-view > .event')
  const sidebar = page.locator('aside .event')
  const errors = []
  page.on('pageerror', e => errors.push(e.message))
  page.on('console', m => { if (m.type() === 'error') errors.push(m.text()) })
  page.on('requestfailed', r => errors.push(r.failure()?.errorText))
  page.on('response', r => { if (r.status() >= 400) errors.push(r.status()) })
  page.setDefaultTimeout(12000)

  async function checkView(id) {
    await page.locator('#' + id + ':focus').waitFor()
    assert.equal(new URL(page.url()).hash, '#' + id)
    assert.equal(await page.locator('.topbar [aria-current]').getAttribute('href'), '#' + id)
    assert.equal(await page.locator('.presentation').getAttribute('aria-pressed'), 'true')
    const visible = await page.evaluate(() => [
      document.body.innerText,
      ...Array.from(document.querySelectorAll('input,textarea,option,title,[aria-label],[title]'),
        e => [e.value, e.ariaLabel, e.getAttribute('title'),
          e.matches('title,option') ? e.textContent : ''].join(' '))
    ].join('\n'))
    assert(!visible.includes(inventory.target), 'inventory connection visible')
    assert(!/127\.0\.0\.1|[A-Za-z0-9._-]+@|\/(?:home|media|Users)\/|\.ssh\//.test(visible),
      'unexpected connection or private path')
  }

  async function save(name, file) {
    const pending = page.waitForEvent('download')
    await click(name)
    const result = await pending
    await result.saveAs(join(output, file))
    return readFile(join(output, file))
  }

  await page.goto(base)
  await page.locator('.presentation').click()
  await label('Load inventory').setInputFiles(inventory.path)
  await page.locator('.counts').waitFor()
  assert.equal(sha(await save('Export inventory', 'inventory.json')), inventory.sha256)
  await page.getByRole('link', { name: 'Deadline Inspector', exact: true }).click()
  await click('Open timing workbench')
  await click('End-to-end timing')
  await chain.locator('.verdict.pass').waitFor()
  for (const sample of samples) {
    const { path, sha256, report, capture, control } = sample
    const bytes = await readFile(path)
    assert.equal(sha(bytes), sha256)
    const raw = JSON.parse(bytes)
    const identity = [raw.origin, raw.run_id, raw.correlation_id ?? '—', raw.clock_domain].join(' · ')
    const stem = sample.file.replace(/\.json$/, '')
    await label('Import application trace').setInputFiles(path)
    await chain.getByText('Trace bytes SHA-256 · ' + sha256, { exact: true }).waitFor()
    assert((await chain.innerText()).includes('Imported · reported origin · ' + identity))
    assert.equal(await page.locator('.factory-view .event, aside .event').count(), 0)
    const verdict = await chain.locator('.verdict').innerText()
    const download = await save('Export timing report', stem + '.report.json')
    const exported = JSON.parse(download)
    assert.equal(exported.source_trace_sha256, sha256)
    assert.deepEqual(await save('Export application trace', stem + '.trace.json'), bytes)
    if (control) {
      assert.match(verdict, /^Indeterminate/)
      assert.equal(exported.status, 'indeterminate')
      assert.equal(exported.global_ns, null)
      assert.equal(exported.first_observed_delay, null)
      assert.equal(exported.causality_proven, false)
      assert.deepEqual(exported.stages, [])
      await chain.getByRole('button', { name: /Show on map/ }).nth(1).click()
      await checkView('topology')
      assert.match(await event.innerText(), /Indeterminate/)
      assert.equal(await map.getByText(/Insufficient data/).count(), 3)
      assert.equal(await map.getByText(/Local OK|Local late|Downstream/).count(), 0)
      assert.equal(await map.locator('path title').filter({ hasText: 'experimental_flow' }).count(), 0)
      await page.screenshot({path:join(output, stem + '-indeterminate.png')})
    } else {
      assert.deepEqual(exported, { ...report, source_trace_sha256: sha256 })
      const miss = report.status === 'miss'
      const global = ms(report.global_ns) + ' / ' + ms(report.global_budget_ns)
      assert.equal(verdict, raw.origin + ' · Global deadline ' + (miss ? 'missed' : 'met') + ' · ' + global)
      assert.equal(await chain.locator('.stage').count(), 3)
      for (const [i, stage] of report.stages.entries()) {
        const card = await chain.locator('.stage').nth(i).innerText()
        assert(card.includes(stage.node_id) && card.includes('inventory match'))
        assert(card.includes(ms(stage.local_ns) + ' / ' + ms(stage.budget_ns)))
        assert(card.includes(i === 0 ? 'Publication ' + ms(stage.publication_ns)
          : 'Handoff ' + ms(stage.transfer_or_release_ns)))
        assert.equal(card.includes('FIRST OBSERVED DELAY'), stage.node_id === report.first_observed_delay)
      }
      if (capture) await page.screenshot({path:join(output, stem + '-trace.png')})
      await button('Show on map').nth(1).click()
      await checkView('topology')
      const banner = await event.innerText()
      assert(banner.includes(identity + ' · Global ' + (miss ? 'MISS' : 'PASS')))
      assert(banner.includes(global))
      if (miss) assert(banner.includes('Overrun ' + ms(report.global_overrun_ns)))
      assert.equal(await map.locator('path title').filter({ hasText: 'experimental_flow' }).count(), 2)
      if (capture) await page.screenshot({path:join(output, stem + '-map.png')})
      for (const stage of report.stages) {
        const card = map.locator('g').filter({ hasText: stage.node_id })
        const text = await card.textContent()
        assert(text.includes(stage.local_status === 'late' ? 'Local late' : 'Local OK'))
        assert.equal(text.includes('Downstream'), stage.downstream_of_observed_delay)
        assert.equal(text.includes('①'), stage.node_id === report.first_observed_delay)
        await card.click()
        const detail = await sidebar.innerText()
        assert(detail.includes(identity))
        assert(detail.includes(ms(stage.local_ns) + ' / ' + ms(stage.budget_ns)))
        assert(detail.includes('Transfer or wait ' + ms(stage.transfer_or_release_ns)))
        if (stage.publication_ns !== null) assert(detail.includes('Publication ' + ms(stage.publication_ns)))
      }
    }
    await click('Return to trace')
    await checkView('deadline-inspector')
    assert((await chain.innerText()).includes(identity))
    assert.deepEqual(errors, [])
    await record({ file:sample.file, sha256, identity, verdict, report_sha256:sha(download),
      control:!!control, representative:!!capture })
  }
}
