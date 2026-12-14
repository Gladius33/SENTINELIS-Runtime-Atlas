import type { GraphNode, GraphSnapshot, Relation } from './types'
export type Translate = (en: string, fr: string) => string
export type Asset = {
  id: string
  parent: string
  kind: string
  name: string
  vendor: string
  model: string
  serial: string
  link: string
  address: string
  network: boolean
  port?: number
  line: number
  live?: string[]
  runtime: boolean
}
export function factoryIndex(graph: GraphSnapshot) {
  const rows =
    graph.sections.find((s) => s.id === 'factory_lab' && s.exit_code === 0)?.output.split(/\r?\n/) ?? []
  const ports = new Set<number>()
  for (const line of graph.sections
    .find((s) => s.id === 'factory_sockets' && s.exit_code === 0)
    ?.output.split('\n') ?? []) {
    if (!/\bLISTEN\b/.test(line)) continue
    const match = line.match(/(?:^|\s)127\.0\.0\.1[.:](\d+)(?:\s|$)/)
    if (match) ports.add(Number(match[1]))
  }
  const runtime = new Set(
    graph.relations.filter((e) => e.kind === 'lab_runtime_claim').map((e) => e.source_id),
  )
  const assets = new Map<string, Asset>(),
    children = new Map<string, string[]>()
  const byId = new Map(graph.nodes.map((n) => [n.node_id, n]))
  let root = ''
  if (rows[0] === 'FACTORY_LAB_V1')
    rows.forEach((row, i) => {
      const fields = row.split('|')
      if (fields[0] === 'LIVE' && fields.length === 5) {
        const asset = assets.get('lab:' + fields[1])
        if (asset) asset.live = fields.slice(2)
        return
      }
      if (fields.length !== 9) return
      const [key, group, kind, name, vendor, model, serial, link, address] = fields
      const id = 'lab:' + key,
        parent = 'lab:' + group
      if (!byId.has(id) || assets.has(id) || (kind !== 'site' && !assets.has(parent))) return
      if (kind === 'site' && !root) root = id
      const network = link === 'Ethernet' || link === 'PROFINET'
      const testPort = 20000 + Number(address.split('.').at(-1))
      const port = network && /^192\.0\.2\.\d+$/.test(address) && ports.has(testPort) ? testPort : undefined
      assets.set(id, {
        id,
        parent,
        kind,
        name,
        vendor,
        model,
        serial,
        link,
        address,
        network,
        port,
        line: i + 1,
        runtime: runtime.has(id),
      })
      if (!children.has(parent)) children.set(parent, [])
      children.get(parent)!.push(id)
    })
  function path(id: string) {
    const chain: Asset[] = []
    let cursor = assets.get(id)
    while (cursor && chain.length < 20) {
      chain.unshift(cursor)
      cursor = assets.get(cursor.parent)
    }
    return chain
  }
  const search = new Map(
    graph.nodes.map((n) => {
      const a = assets.get(n.node_id)
      return [
        n.node_id,
        [n.node_id, n.kind, n.label, n.facet, a?.vendor, a?.model, a?.serial, a?.link, a?.address]
          .join(' ')
          .toLowerCase(),
      ]
    }),
  )
  return { assets, children, path, byId, root, search }
}
export type Index = ReturnType<typeof factoryIndex>

// Projection annotations remain separate. Only add items absent from the source.
export function withProjection(graph: GraphSnapshot, projection?: GraphSnapshot): GraphSnapshot {
  if (!projection) return graph
  const ids = new Set(graph.nodes.map((n) => n.node_id))
  const key = (e: Relation) => JSON.stringify([e.source_id, e.target_id, e.kind])
  const keys = new Set(graph.relations.map(key))
  return {
    ...graph,
    nodes: [...graph.nodes, ...projection.nodes.filter((n) => !ids.has(n.node_id))],
    relations: [...graph.relations, ...projection.relations.filter((e) => !keys.has(key(e)))],
  }
}
export function neighbors(id: string, edges: Relation[]) {
  const ids = new Set<string>()
  for (const e of edges) {
    if (e.source_id === id) ids.add(e.target_id)
    if (e.target_id === id) ids.add(e.source_id)
  }
  return ids
}
export function scopeNodes(index: Index, scope: string, edges: Relation[], deep: boolean) {
  const ids = new Set([scope])
  const here = index.assets.get(scope)
  const children = index.children.get(scope) ?? []
  for (const child of children) {
    ids.add(child)
    if (deep || here?.kind === 'sector' || here?.kind === 'machine') {
      for (const id of index.children.get(child) ?? []) ids.add(id)
    }
  }
  if (deep) for (const id of ids) for (const child of index.children.get(id) ?? []) ids.add(child)
  if (!children.length || here?.kind === 'machine') {
    // The parent area is already in the breadcrumb, outside the machine.
    for (const id of neighbors(scope, edges)) if (here?.kind !== 'machine' || id !== here.parent) ids.add(id)
  }
  return Array.from(ids, (id) => index.byId.get(id)).filter((n): n is GraphNode => !!n)
}
