// Fixed field order matches serde_json::to_vec(&Snapshot) in aegis-core.
// Reject unknown fields rather than hashing a lossy projection of an input.
export function snapshotText(input) {
  function check(ok) {
    if (!ok) throw Error('Invalid inventory v1')
  }
  function record(value, fields) {
    check(
      value &&
        typeof value === 'object' &&
        !Array.isArray(value) &&
        Object.keys(value).length === fields.length &&
        fields.every((k) => Object.hasOwn(value, k)),
    )
  }
  const encoder = new TextEncoder()
  function string(value, limit, empty = false) {
    check(
      typeof value === 'string' &&
        (empty || value.trim()) &&
        !/[\uD800-\uDFFF]/u.test(value) &&
        encoder.encode(value).length <= limit,
    )
  }
  function facetValue(facet) {
    check(['observed', 'declared', 'inferred', 'unknown'].includes(facet))
  }
  record(input, ['schema', 'target', 'nodes', 'relations', 'sections'])
  const { schema, target, nodes, relations, sections } = input
  check(schema === 'aegis.inventory/v1')
  string(target, 256)
  check(
    Array.isArray(nodes) &&
      nodes.length <= 10000 &&
      Array.isArray(relations) &&
      relations.length <= 20000 &&
      Array.isArray(sections) &&
      sections.length <= 64,
  )
  const ids = new Set(),
    edges = new Set(),
    probes = new Set()
  return JSON.stringify({
    schema,
    target,
    nodes: nodes.map((n) => {
      record(n, ['node_id', 'kind', 'label', 'facet'])
      const { node_id, kind, label, facet } = n
      string(node_id, 256)
      string(kind, 128)
      string(label, 512)
      facetValue(facet)
      check(!ids.has(node_id))
      ids.add(node_id)
      return { node_id, kind, label, facet }
    }),
    relations: relations.map((r) => {
      record(r, ['source_id', 'target_id', 'kind', 'facet'])
      const { source_id, target_id, kind, facet } = r
      string(kind, 128)
      facetValue(facet)
      const key = JSON.stringify([source_id, target_id, kind])
      check(ids.has(source_id) && ids.has(target_id) && !edges.has(key))
      edges.add(key)
      return { source_id, target_id, kind, facet }
    }),
    sections: sections.map((s) => {
      record(s, ['id', 'exit_code', 'output'])
      const { id, exit_code, output } = s
      string(id, 128)
      string(output, 262144, true)
      check(Number.isInteger(exit_code) && exit_code >= 0 && exit_code <= 255 && !probes.has(id))
      probes.add(id)
      return { id, exit_code, output }
    }),
  })
}
export async function sha256(bytes) {
  const digest = await crypto.subtle.digest('SHA-256', bytes)
  return Array.from(new Uint8Array(digest), (n) => n.toString(16).padStart(2, '0')).join('')
}
export async function identify(input, origin) {
  const text = snapshotText(input)
  const digest = await sha256(new TextEncoder().encode(text))
  return { graph: input, origin, text, digest, loadedAt: new Date().toISOString() }
}
