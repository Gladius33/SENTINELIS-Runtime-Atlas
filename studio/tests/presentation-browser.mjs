import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFile } from 'node:fs/promises'

const sha = (bytes) => createHash('sha256').update(bytes).digest('hex')

// Runs on the same isolated fixture server as the historical browser suite.
export async function presentationBrowser(browser, base, graph) {
  const page = await browser.newPage({ viewport: { width: 1910, height: 763 } })
  const errors = []
  page.on('pageerror', (e) => errors.push(e.message))
  page.on('response', (r) => {
    if (r.status() >= 400) errors.push(r.status())
  })
  page.setDefaultTimeout(9000)
  const button = (name) => page.getByRole('button', { name, exact: true })
  const click = (name) => button(name).click()
  const label = (name) => page.getByLabel(name, { exact: true })
  const locate = (selector) => page.locator(selector)
  const upload = (control, buffer) =>
    label(control).setInputFiles({ name: 'fixture.json', mimeType: 'application/json', buffer })
  const download = async (name) => {
    const pending = page.waitForEvent('download')
    await click(name)
    return readFile(await (await pending).path())
  }
  async function active(id) {
    await locate('#' + id + ':focus').waitFor()
    assert.equal(new URL(page.url()).hash, '#' + id)
    assert.equal(await locate('.topbar [aria-current]').getAttribute('href'), '#' + id)
  }
  await page.goto(base + '#inventory')
  await active('inventory')
  graph.target = 'sample@lab.example'
  graph.nodes[0].label = graph.target
  // Ten sectors make the initial scope taller than the viewport.
  for (let i = 1; i <= 9; i++) {
    const id = 'sector' + i
    graph.sections[0].output += '\n' + id + '|plant|sector|Sector ' + i + '|-|-|-|-|-'
    graph.nodes.push({ node_id: 'lab:' + id, label: id, kind: 'lab_sector', facet: 'declared' })
    graph.relations.push({
      source_id: 'lab:plant',
      target_id: 'lab:' + id,
      kind: 'lab_contains',
      facet: 'declared',
    })
  }
  // The local-only filter excludes the center of the machine. Do not
  // place its devices in both the generic grid and the machine columns.
  for (let i = 0; i < 5; i++) {
    const id = 'input' + i
    graph.sections[0].output += '\n' + id + '|l1-conv-m1|sensor|Input|Test|IO|SIM-0001' + i + '|SPI|CS ' + i
    graph.nodes.push({ node_id: 'lab:' + id, label: id, kind: 'lab_sensor', facet: 'declared' })
    graph.relations.push({
      source_id: 'lab:l1-conv-m1',
      target_id: 'lab:' + id,
      kind: 'lab_contains',
      facet: 'declared',
    })
  }
  await upload('Load inventory', Buffer.from(JSON.stringify(graph)))
  await locate('.counts').filter({ hasText: '11 fully in frame' }).waitFor()
  await locate('.map').getByText('1 child', { exact: true }).waitFor()
  await label('SSH user@host').fill(graph.target)
  const inventory = await download('Export inventory')
  await locate('.presentation').click()
  for (const name of ['Production', 'Line one', 'Conveyor']) {
    await locate('.factory-tile').filter({ hasText: name }).getByRole('button', { name: /Open/ }).click()
  }
  await label('Attachment filter').selectOption('local')
  const nodes = await locate('.map g').evaluateAll((nodes) => nodes.map((n) => n.getAttribute('aria-label')))
  assert.equal(nodes.length, 7)
  assert.equal(new Set(nodes).size, 7)
  await click('Raw technical graph')
  await locate('.map g').first().press('Enter')
  assert.doesNotMatch(await locate('body').innerText(), /sample@lab/)
  assert.equal(await label('SSH user@host').count(), 0)
  assert.deepEqual(await download('Export inventory'), inventory)
  await click('Enrich topology')
  await page.getByText(/Non-atomic observations/).waitFor()
  await click('FR')
  await page.getByText(/Observations non atomiques/).waitFor()
  await click('EN')
  await click('Open timing workbench')
  await click('End-to-end timing')
  await active('deadline-inspector')
  const raw = await download('Export application trace')
  const traceLabel = 'Import application trace'
  const project = () => button('Show on map').nth(1).click()
  await project()
  for (const late of [true, false, true, false]) {
    await click('Return to trace')
    await active('deadline-inspector')
    await click(late ? 'Synthetic sensor delay' : 'Synthetic reference')
    await project()
    await active('topology')
    const event = await locate('.factory-view > .event').innerText()
    assert(event.includes(late ? 'fixture-late' : 'fixture-baseline'))
    assert(event.includes(late ? 'Global MISS' : 'Global PASS'))
    assert(event.includes((late ? '115' : '55') + '.000 ms / 100.000 ms'))
    const paths = locate('.map path[marker-end]')
    assert.equal(await paths.locator('title').filter({ hasText: 'experimental_flow' }).count(), 2)
    const routes = await paths.evaluateAll((nodes) => nodes.map((n) => n.getAttribute('d')))
    assert.equal(new Set(routes).size, routes.length)
    const sensor = locate('.map g').filter({ hasText: 'presence1' })
    await sensor.focus()
    assert.match(
      await page.getByRole('tooltip').innerText(),
      late ? /Publication 75\.000 ms/ : /Publication 15\.000 ms/,
    )
    await sensor.press('Space')
    assert.match(await locate('aside .event').innerText(), /Local \/ budget/)
    assert.equal(await locate('.presentation').getAttribute('aria-pressed'), 'true')
  }
  await click('Return to trace')
  for (const mutate of [
    (stage) => delete stage.correlation_id,
    (stage) => (stage.correlation_id = 'other'),
    (stage) => (stage.clock_domain = 'other'),
    (stage) => delete stage.finished_ns,
    (stage) => (stage.finished_ns = stage.received_ns - 1),
    (stage) => stage.received_ns--,
    (stage) => (stage.finished_ns = 'bad'),
  ]) {
    await click('Synthetic sensor delay')
    await project()
    await click('Return to trace')
    const invalid = JSON.parse(raw)
    mutate(invalid.stages[1])
    await upload(traceLabel, Buffer.from(JSON.stringify(invalid)))
    await locate('.verdict.indeterminate').waitFor()
    assert.equal(await locate('.factory-view .event').count(), 0)
    const result = JSON.parse(await download('Export timing report'))
    assert.equal(result.first_observed_delay, null)
    assert.deepEqual(result.stages, [])
  }
  await upload(traceLabel, raw)
  await locate('#chain-timing .verdict.pass').waitFor()
  const report = await download('Export timing report')
  assert.equal(JSON.parse(report).source_trace_sha256, sha(raw))
  assert.deepEqual(await download('Export application trace'), raw)
  for (const invalid of [report, Buffer.from('{')]) {
    await click('Synthetic reference')
    await project()
    await click('Return to trace')
    await upload(traceLabel, invalid)
    await locate('#chain-timing [role=alert]').waitFor()
    assert.equal(await locate('.factory-view .event, #chain-timing .verdict').count(), 0)
  }
  await page.setViewportSize({ width: 768, height: 1024 })
  await label('Jump to workspace').selectOption('topology')
  await active('topology')
  await locate('.presentation').click()
  assert.equal(await label('SSH user@host').inputValue(), graph.target)
  assert.deepEqual(errors, [])
  await page.close()
  console.log('Presentation, navigation, framing, timing transitions and trace files PASS')
}
