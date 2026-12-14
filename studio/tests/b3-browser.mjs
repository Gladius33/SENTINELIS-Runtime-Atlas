// Run from the qualification checkout against the existing local Studio candidate.
import { finalize, verifySaved } from './b3-review.mjs'
import { mkdir, readFile, appendFile, realpath } from 'node:fs/promises'
import { join, resolve, sep } from 'node:path'
import { fileURLToPath } from 'node:url'
import assert from 'node:assert/strict'
import { replay, sha } from './b3-replay.mjs'

const [url, inventoryPath, inventoryDigest, root, recalculation, output] = process.argv.slice(2)
assert(output, 'Expected Studio URL, inventory path, inventory digest, campaign root, oracle JSON, new output')
const verifyOnly = url === '--verify-only'
if (!verifyOnly) assert.match(url, /^http:\/\/127\.0\.0\.1:\d+\/?$/)
const inventory = await readFile(inventoryPath)
assert.equal(sha(inventory), inventoryDigest)
const graph = JSON.parse(inventory)
const planBytes = await readFile(recalculation)
const plan = JSON.parse(planBytes)
assert.equal(plan.schema, 'aegis.b3-recalculation/v1')
assert.equal(plan.samples.length, 20)
assert.equal(plan.controls.length, 2)
const samples = []
for (const [index, sample] of plan.samples.entries()) {
  const mode = index % 2 ? 'late' : 'baseline'
  const expected = String(1 + Math.floor(index / 2)).padStart(2, '0') + '-' + mode + '.json'
  assert.equal(sample.file, expected)
  assert.equal(sample.mode, mode)
  assert.equal(sample.report.origin, 'qnx8-application')
  assert.equal(sample.report.status, mode === 'late' ? 'miss' : 'pass')
  assert.equal(sample.expected_pattern_observed, true)
  for (const stage of sample.report.stages) {
    assert.equal(graph.nodes.filter(node => node.node_id === stage.node_id).length, 1)
  }
  const analysis = await readFile(join(root, 'analysis', expected.replace('.json', '.report.json')))
  assert.equal(sha(analysis), sample.analysis_sha256)
  samples.push({ ...sample, path:join(root, 'native-chain', expected),
    capture:plan.statistics[mode].representative === expected })
  // Each negative control immediately follows a real, projected result.
  if (index === 9 || index === 19) {
    const control = plan.controls[index === 9 ? 0 : 1]
    assert.equal(control.file, index === 9 ? 'missing-correlation.json' : 'different-clock.json')
    samples.push({ ...control, path:join(root, 'negative-controls', control.file), control:true })
  }
}
assert.equal(samples.filter(s => s.capture).length, 2)
if (verifyOnly) {
  const digest = await verifySaved(output, samples, inventoryDigest, sha(planBytes))
  console.log('Saved UI exports consistent, complete.json SHA-256 ' + digest)
} else {
  await runBrowser()
}

async function runBrowser() {
  const { chromium } = await import('playwright')
  const parent = await realpath(resolve(output, '..'))
  for (const source of [root, fileURLToPath(new URL('../..', import.meta.url))]) {
    const protectedRoot = await realpath(source)
    assert(parent !== protectedRoot && !parent.startsWith(protectedRoot + sep))
  }
  process.umask(0o077)
  await mkdir(output, {mode:0o700})
  const browser = await chromium.launch({ headless:true, executablePath:process.env.B3_BROWSER || undefined })
  try {
    const page = await browser.newPage({viewport:{width:1910,height:820}})
    await replay(page, url, {path:inventoryPath, sha256:inventoryDigest, target:graph.target},
      samples, output, async row => {
        await appendFile(join(output, 'imports.jsonl'), JSON.stringify(row) + '\n')
      })
  } finally {
    await browser.close()
  }
  await finalize(output, samples, inventoryDigest, sha(planBytes), browser.version())
  console.log('Saved UI exports consistent, complete.json SHA-256 ' +
    await verifySaved(output, samples, inventoryDigest, sha(planBytes)))
}
