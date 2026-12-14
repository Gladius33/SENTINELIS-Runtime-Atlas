import { replayFixture } from './b3-fixture.mjs'
import { presentationBrowser } from './presentation-browser.mjs'
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFile } from 'node:fs/promises'

// Small industrial branch alongside enough technical nodes to force pagination.
function fixture() {
  const rows = [
    'plant|-|site|Synthetic site|-|-|-|-|-',
    'production|plant|sector|Production|-|-|-|-|-',
    'line|production|area|Line one|-|-|-|-|-',
    'l1-conv-m1|line|machine|Conveyor|Example|Test|SIM-00001|-|-',
    'l1-conv-m1-presence1|l1-conv-m1|sensor|Presence|Example|Local|SIM-00006|SPI|CS 0',
    'l1-conv-m1-plc|l1-conv-m1|controller|Controller|Example|PLC|SIM-00007|Ethernet|192.0.2.3',
    'l1-conv-m1-drive|l1-conv-m1|actuator|Drive|Example|Drive|SIM-00008|PROFINET|192.0.2.4',
    'robot|l1-conv-m1|robot|Robot|ABB|Test|SIM-00009|Ethernet|192.0.2.5',
    'local|robot|sensor|Local serial|Example|UART test|SIM-00010|UART|UART 1',
  ]
  const graph = {
    target: 'SYNTHETIC-LARGE',
    schema: 'aegis.inventory/v1',
    nodes: [{ node_id: 'target', kind: 'target', label: 'Test', facet: 'declared' }],
    relations: [],
    sections: [
      { id: 'factory_lab', exit_code: 0, output: ['FACTORY_LAB_V1', ...rows].join('\n') },
      { id: 'factory_sockets', exit_code: 0, output: 'tcp 0 0 127.0.0.1.20003 *.* LISTEN' },
    ],
  }
  for (const row of rows) {
    const [id, parent, kind, label, , , , link] = row.split('|')
    const node_id = 'lab:' + id
    graph.nodes.push({ node_id, kind: 'lab_' + kind, label, facet: 'declared' })
    const edge = {
      source_id: parent === '-' ? 'target' : 'lab:' + parent,
      target_id: node_id,
      kind: 'lab_contains',
      facet: 'declared',
    }
    graph.relations.push(edge)
    if (link !== '-')
      graph.relations.push({
        ...edge,
        kind: ['Ethernet', 'PROFINET'].includes(link) ? 'lab_network_attachment' : 'lab_local_attachment',
      })
  }
  for (let i = 1; i <= 1200; i++) {
    graph.nodes.push({ node_id: 'test:' + i, kind: 'test', label: 'Test ' + i, facet: 'inferred' })
    graph.relations.push({
      source_id: 'target',
      target_id: 'test:' + i,
      kind: 'membership',
      facet: 'inferred',
    })
  }
  return graph
}
export async function industrialBrowser(browser, base) {
  const page = await browser.newPage()
  const errors = []
  page.on('pageerror', (e) => errors.push(e.message))
  page.setDefaultTimeout(9000)
  const button = (name) => page.getByRole('button', { name, exact: true })
  const label = (name) => page.getByLabel(name, { exact: true })
  const click = (name) => button(name).click()
  async function exportFile(name) {
    const dl = page.waitForEvent('download')
    await click(name)
    return readFile(await (await dl).path())
  }
  await page.goto(base)
  // Exercise the file that ships with the jury walkthrough.
  const conveyor = new URL('../../examples/conveyor.synthetic.json', import.meta.url)
  await label('Load inventory').setInputFiles({
    name: 'conveyor.synthetic.json', mimeType: 'application/json', buffer: await readFile(conveyor),
  })
  await page.locator('.counts').filter({ hasText: '8 nodes' }).waitFor()
  await click('Open timing workbench')
  await click('End-to-end timing')
  const demo = page.locator('#chain-timing')
  await demo.locator('.verdict.pass').waitFor()
  await click('Synthetic sensor delay')
  await demo.locator('.verdict.miss').filter({ hasText: '115.000 ms' }).waitFor()
  await demo.getByRole('button', { name: 'Show on map', exact: true }).nth(1).click()
  await page.locator('.factory-view > .event').filter({ hasText: '115.000 ms' }).waitFor()
  await click('Return to trace')
  await click('Different clocks')
  await demo.locator('.verdict.indeterminate').waitFor()
  assert.deepEqual(errors, [])
  await page.goto(base)
  await page.reload()
  const input = fixture()
  const load = () =>
    label('Load inventory').setInputFiles({
      name: 'fixture.json',
      mimeType: 'application/json',
      buffer: Buffer.from(JSON.stringify(input)),
    })
  await load()
  await page.locator('.counts').filter({ hasText: '1210 nodes' }).waitFor()
  const open = async (text) =>
    page.locator('.factory-tile').filter({ hasText: text }).getByRole('button', { name: /Open/ }).click()
  for (const name of ['Production', 'Line one', 'Conveyor']) await open(name)
  const map = page.locator('.map')
  assert.equal(await map.locator('g').count(), 6)
  await label('Attachment filter').selectOption('local')
  assert.equal(await map.locator('g').count(), 2)
  await label('Attachment filter').selectOption('network')
  assert.equal(await map.locator('g').count(), 3)
  await label('Attachment filter').selectOption('all')
  await label('Relation type').selectOption('lab_contains')
  assert.equal(await map.locator('path[marker-end]').count(), 5)
  await click('Zoom in')
  await button('120%').waitFor()
  await click('Fit view')
  await click('Center')
  await click('Reset filters')
  await click('Raw technical graph')
  await click('Next')
  await label('Node provenance').selectOption('inferred')
  await label('Equipment').selectOption('test')
  await label('Filter topology').fill('test:1200')
  await page.locator('.matches button').click()
  await page.locator('aside code').filter({ hasText: 'test:1200' }).waitFor()
  const select = async (text) => {
    await label('Filter topology').fill(text)
    await page.locator('.matches button').first().click()
  }
  await select('ABB')
  assert.match(await page.locator('aside').innerText(), /Test port unverified/)
  await select('UART')
  assert.match(await page.locator('aside').innerText(), /no IP/)
  await select('SIM-00006')
  assert.match(await page.locator('aside').innerText(), /SPI.*no IP/)
  await label('Declare subject role').selectOption('sensor')
  await select('lab:l1-conv-m1-plc')
  assert.match(await page.locator('aside').innerText(), /20003.*LISTEN/)
  await label('Declare subject role').selectOption('controller')
  await label('Criticality').selectOption('critical')
  await label('Dependency target').selectOption('lab:l1-conv-m1-presence1')
  await click('Add declared relation')
  await page.getByRole('link', { name: 'Threats', exact: true }).click()
  await click('Import declared dependency model')
  await label('Threat health 0').selectOption('compromised')
  await label('Threat health 1').selectOption('healthy')
  await click('Analyze threat model')
  await page.locator('.impact .hold').filter({ hasText: 'lab:l1-conv-m1-plc' }).waitFor()
  const digest = createHash('sha256')
    .update(await exportFile('Export inventory'))
    .digest('hex')
  const review = JSON.parse(await exportFile('Export threat review'))
  assert.equal(review.source_snapshot_sha256, digest)
  await page.locator('aside').getByLabel('Required').uncheck()
  await click('Import declared dependency model')
  await label('Threat health 0').selectOption('compromised')
  await label('Threat health 1').selectOption('healthy')
  await click('Analyze threat model')
  await page.locator('.impact .review').filter({ hasText: 'lab:l1-conv-m1-plc' }).waitFor()
  await click('Use declared subjects')
  await click('Load current IR into editor')
  await page.getByText(/Validated shared IR/).waitFor()
  const good = await label('Workflow JSON').inputValue()
  assert.equal(JSON.parse(good).source_snapshot_sha256, digest)
  await label('Workflow source').fill('invalid source')
  await click('Compile workflow source')
  await page.locator('.policy-panel [role=alert]').waitFor()
  assert.equal(await label('Workflow JSON').inputValue(), good)
  await click('Simulate workflow')
  await page.getByRole('heading', { name: 'Simulation report' }).waitFor()
  assert.equal(JSON.parse(await exportFile('Export workflow report')).source_snapshot_sha256, digest)
  await click('Stage QNX policy')
  await page.getByRole('heading', { name: 'Review-only fragment' }).waitFor()
  assert.equal(JSON.parse(await exportFile('Export policy intent')).forbid.length, 1)
  await click('Open timing workbench')
  await click('End-to-end timing')
  await click('Synthetic sensor delay')
  await page.getByText(/Global deadline missed/).waitFor()
  await page.getByRole('button', { name: 'Show on map' }).nth(1).click()
  await map.getByText(/Late pub/).waitFor()
  assert.equal(await map.getByText(/Local OK.*Downstream/).count(), 2)
  assert.equal(await map.locator('path title').filter({ hasText: 'experimental_flow' }).count(), 2)
  for (const [width, height] of [
    [1920, 1080],
    [1910, 763],
    [1366, 768],
    [1280, 720],
    [1024, 768],
    [768, 1024],
  ]) {
    await page.setViewportSize({ width, height })
    for (const lang of ['en', 'fr']) {
      if (lang === 'fr') await click('FR')
      await page.locator('html[lang=' + lang + ']').waitFor()
      const dims = await page.evaluate(() => [
        document.documentElement.scrollWidth,
        document.documentElement.clientWidth,
      ])
      assert.equal(dims[0], dims[1], width + ' ' + lang + ' page overflow ' + dims)
      assert.equal(await page.locator('aside').evaluate((e) => e.scrollWidth <= e.clientWidth), true)
    }
    await click('EN')
  }
  await click('Return to trace')
  await click('Missing correlation')
  await page.getByText(/Indeterminate —/).waitFor()
  await page
    .getByRole('button', { name: /Show on map/ })
    .first()
    .click()
  assert.equal(await map.getByText(/Insufficient data/).count(), 3)
  assert.equal(await map.getByText(/Downstream/).count(), 0)
  await click('Clear timing overlay')
  const full = JSON.parse(await exportFile('Export full map'))
  assert.deepEqual(full.inventory, input)
  assert.equal(full.source_snapshot_sha256, digest)
  assert.equal(full.declarations.length, 1)
  const draft = JSON.parse(await exportFile('Export subject draft'))
  assert.equal(draft.subjects.length, 2)
  assert.equal(draft.relations[0].required, false)
  assert.equal(draft.source_snapshot_sha256, digest)
  assert.equal(await label('Workflow JSON').inputValue(), good)
  assert.equal(await button('Export policy review bundle').count(), 1)
  await label('Jump to workspace').selectOption('audits')
  await page.locator('#audits:focus').waitFor()
  await label('SSH user@host').fill('fixture@localhost')
  const script = 'echo fixture\n'
  await label('Import script').setInputFiles({
    name: 'fixture.sh',
    mimeType: 'text/plain',
    buffer: Buffer.from(script),
  })
  await click('Review exact script')
  await page
    .locator('#audits code')
    .filter({ hasText: createHash('sha256').update(script).digest('hex') })
    .waitFor()
  await label('I authorize this exact script on this lab target.').check()
  assert.equal(await button('Execute once').isEnabled(), true)
  assert.equal(await page.locator('#audits .review pre').textContent(), script)
  const changed = script.replace('fixture', 'fixturE')
  await label('Audit script').fill(changed)
  assert.equal(await button('Execute once').count(), 0)
  await click('Review exact script')
  await page
    .locator('#audits code')
    .filter({ hasText: createHash('sha256').update(changed).digest('hex') })
    .waitFor()
  assert(await button('Execute once').isDisabled())
  await label('Import script').setInputFiles({
    name: 'fixture.sh',
    mimeType: 'text/plain',
    buffer: Buffer.from(script),
  })
  await click('Review exact script')
  await page
    .locator('#audits code')
    .filter({ hasText: createHash('sha256').update(script).digest('hex') })
    .waitFor()
  assert(await button('Execute once').isDisabled())
  await label('I authorize this exact script on this lab target.').check()
  await label('SSH user@host').fill('second@localhost')
  assert.equal(await button('Execute once').count(), 0)
  input.nodes.at(-1).label = 'New sample'
  page.once('dialog', (dialog) => dialog.dismiss())
  await load()
  assert.equal(JSON.parse(await exportFile('Export subject draft')).subjects.length, 2)
  page.once('dialog', (dialog) => dialog.accept())
  await load()
  await page.getByText(/results may be stale/).waitFor()
  await page.getByText(/Stale · previous inventory/).waitFor()
  const replacement = createHash('sha256')
    .update(await exportFile('Export inventory'))
    .digest('hex')
  assert.notEqual(replacement, digest)
  assert.equal(JSON.parse(await exportFile('Export subject draft')).source_snapshot_sha256, replacement)
  assert.equal(JSON.parse(await exportFile('Export threat review')).source_snapshot_sha256, digest)
  assert.equal(JSON.parse(await exportFile('Export subject draft')).subjects.length, 0)
  assert.equal(JSON.parse(await exportFile('Export workflow report')).source_snapshot_sha256, digest)
  assert.deepEqual(errors, [])
  await page.close()
  await presentationBrowser(browser, base, fixture())
  await replayFixture(browser, base, fixture())
  console.log('Industrial topology, evidence, timing, editors, review, six sizes × EN/FR PASS')
}
