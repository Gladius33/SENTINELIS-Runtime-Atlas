import { test } from 'node:test'
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFile } from 'node:fs/promises'
import { identify, snapshotText } from '../src/snapshot.mjs'
const input = JSON.parse(await readFile(new URL('../../examples/synthetic-inventory.json', import.meta.url)))
test('v1 snapshot export bytes and identity ignore key order and input whitespace', async () => {
  const graph = structuredClone(input)
  graph.sections[0].output = 'µ\t\n\u0000💡'
  const a = await identify(graph, 'discovery')
  graph.nodes = graph.nodes.map(({ node_id, kind, label, facet }) => ({ facet, kind, node_id, label }))
  const b = await identify({ sections: graph.sections, ...graph }, 'import')
  assert.deepEqual(JSON.parse(b.text), graph)
  assert.equal(a.digest, b.digest)
  assert.equal(a.digest, createHash('sha256').update(b.text).digest('hex'))
  graph.sections[0].output += ' '
  assert.notEqual((await identify(graph, 'import')).digest, a.digest)
  graph.nodes.reverse()
  assert.notEqual(snapshotText(graph), a.text)
})
test('rejects invalid snapshots without stripping unrecognised data', () => {
  for (const bad of [
    { extra: 1 },
    { sections: [{ id: 'p', exit_code: 256, output: '' }] },
    { nodes: [] },
    { nodes: input.nodes.concat(input.nodes) },
    { target: '\ud800' },
  ])
    assert.throws(() => snapshotText({ ...input, ...bad }), /Invalid inventory/)
})
