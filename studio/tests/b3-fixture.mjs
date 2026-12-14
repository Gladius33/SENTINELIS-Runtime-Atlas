import { mkdtemp, writeFile, appendFile, readFile } from 'node:fs/promises'
import { join } from 'node:path'
import { execFileSync } from 'node:child_process'
import { fileURLToPath } from 'node:url'
import { tmpdir } from 'node:os'
import assert from 'node:assert/strict'
import { chainFixture, analyzeChain } from '../src/chain-analysis.mjs'
import { snapshotText } from '../src/snapshot.mjs'
import { finalize, verifySaved } from './b3-review.mjs'
import { replay, sha } from './b3-replay.mjs'

// Exercises the same UI driver using explicitly synthetic samples only.
export async function replayFixture(browser, base, graph) {
  const output = await mkdtemp(join(tmpdir(), 'replay-fixture-'))
  const page = await browser.newPage({ viewport: { width: 1910, height: 820 } })
  try {
    const path = join(output, 'fixture.json')
    const data = snapshotText(graph)
    await writeFile(path, data)
    const samples = []
    const root = fileURLToPath(new URL('../..', import.meta.url))
    const plan = JSON.parse(execFileSync('python3', ['-B', 'tests/b3_ui_fixture.py'], {
      cwd:root, env:{ ...process.env, PYTHONPATH:root }, encoding:'utf8'
    }))
    assert.equal(plan.length, 20)
    assert.deepEqual(plan.filter(p => p.capture).map(p => p.file), ['05-baseline.json', '05-late.json'])
    async function add(file, trace, report, capture = false) {
      assert.equal(trace.origin, 'synthetic')
      assert.deepEqual(analyzeChain(trace), report)
      const bytes = JSON.stringify(trace) + '\n'
      const path = join(output, file)
      await writeFile(path, bytes, {flag:'wx'})
      samples.push({ file, path, sha256:sha(bytes), report, capture, control:report.status === 'indeterminate' })
    }
    for (const [i, sample] of plan.entries()) {
      await add(sample.file, sample.trace, sample.report, sample.capture)
      if (i === 9 || i === 19) {
        const name = i === 9 ? 'unknown' : 'clock'
        const trace = chainFixture(name)
        const report = analyzeChain(trace)
        assert.equal(report.status, 'indeterminate')
        await add(name + '.json', trace, report)
      }
    }
    await replay(page, base, {path, target:graph.target, sha256:sha(data)},
      samples, output, row => appendFile(join(output, 'imports.jsonl'), JSON.stringify(row) + '\n'))
    await page.close()
    const inputs = [output, samples, sha(data), sha(JSON.stringify(plan))]
    await finalize(...inputs, browser.version())
    const digest = await verifySaved(...inputs)
    assert.equal(digest, sha(await readFile(join(output, 'complete.json'))))
    // Deliberately change a copy of the synthetic report, never a campaign.
    const file = join(output, '10-late.report.json')
    const original = await readFile(file)
    await appendFile(file, '\n')
    await assert.rejects(verifySaved(...inputs), /saved report hash/)
    await writeFile(file, original)
    assert.equal(await verifySaved(...inputs), digest)
    console.log('Offline driver compared 20 Python expectations and 2 controls, synthetic fixtures only')
    console.log('Rechecked 22 saved trace/report pairs and 6 PNGs, detected modified test report')
  } finally {
    if (!page.isClosed()) await page.close()
  }
}
