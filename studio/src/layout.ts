import type { GraphNode } from './types'
import type { Index } from './industrial'
export const width = 212,
  height = 86
const gap = 64,
  pitch = height + 18,
  margin = 44
type Placed = { node: GraphNode; x: number; y: number }
export function place(nodes: GraphNode[], scope: string, index: Index) {
  const center = nodes.find((n) => n.node_id === scope)
  const others = nodes.filter((n) => n !== center)
  const lanes: GraphNode[][] = [[], [], []]
  const here = index.assets.get(scope)
  if (center) {
    lanes[1].push(center)
    for (const n of others) {
      const a = index.assets.get(n.node_id)
      if (here?.kind === 'machine' && a) lanes[a.network ? 2 : 0].push(n)
      else if (here?.kind === 'sector' && a) lanes[a.kind === 'area' ? 0 : 2].push(n)
      else lanes[lanes[0].length <= lanes[2].length ? 0 : 2].push(n)
    }
    if (here?.kind === 'sector') [lanes[0], lanes[1]] = [lanes[1], lanes[0]]
  } else {
    const size = Math.max(1, Math.ceil(nodes.length / 3))
    others.forEach((n, i) => lanes[Math.floor(i / size)].push(n))
  }
  if (center && here?.kind === 'machine' && nodes.length > 6) {
    // Separate nested bus devices from the machine's direct attachments.
    const devices = others.filter((n) => index.assets.has(n.node_id))
    lanes[0] = devices.filter((n) => {
      const asset = index.assets.get(n.node_id)!
      return !asset.network && asset.parent === scope
    })
    lanes[1].push(...others.filter((n) => !index.assets.has(n.node_id)))
    lanes[2] = devices.filter((n) => index.assets.get(n.node_id)!.network)
    lanes.unshift(
      devices.filter((n) => {
        const asset = index.assets.get(n.node_id)!
        return !asset.network && asset.parent !== scope
      }),
    )
  }
  const columns = lanes.filter((l) => l.length)
  const rows = Math.max(1, ...columns.map((l) => l.length))
  const placed: Placed[] = []
  columns.forEach((lane, i) =>
    lane.forEach((node, j) =>
      placed.push({
        node,
        x: margin + i * (width + gap),
        y: 20 + pitch * ((rows - lane.length) / 2 + j),
      }),
    ),
  )
  return {
    placed,
    width: Math.max(1, columns.length) * (width + gap) - gap + margin * 2,
    height: rows * pitch + 40 - 18,
  }
}
export function route(a: Placed, b: Placed, kind: string, placed: Placed[]) {
  // Opposite dependency and flow directions must not share ports.
  const flow = kind === 'experimental_flow'
  const offset = flow ? -28 : kind === 'declared_dependency' ? 26 : kind === 'lab_contains' ? -10 : 7
  const y = a.y + height / 2 + offset
  const end = b.y + height / 2 + offset
  if (a.x === b.x) {
    const x = a.x + width
    if (a === b) return 'M' + x + ' ' + y + 'c24 -28 24 28 0 16'
    const bend = x + (flow ? 50 : 30)
    return `M${x} ${y} C${bend} ${y} ${bend} ${end} ${x} ${end}`
  }
  const sign = a.x < b.x ? 1 : -1
  const from = a.x + (sign > 0 ? width : 0)
  const to = b.x + (sign > 0 ? 0 : width)
  const mid = (from + to) / 2
  if (Math.abs(to - from) > gap && (flow || kind === 'declared_dependency')) {
    // Cross the middle column in a free row gutter, clear of the cards.
    const middle = placed.filter((p) => Math.min(a.x, b.x) < p.x && p.x < Math.max(a.x, b.x))
    const row = middle.reduce((best, p) => (Math.abs(p.y - y) < Math.abs(best.y - y) ? p : best))
    const lane = row.y - (flow ? 13 : 5)
    const left = from + sign * (flow ? 22 : 42)
    const right = to - sign * (flow ? 22 : 42)
    return `M${from} ${y} C${left} ${y} ${left} ${lane} ${from + sign * gap} ${lane} H${to - sign * gap} C${right} ${lane} ${right} ${end} ${to} ${end}`
  }
  const bend = mid + sign * offset * 0.6
  return `M${from} ${y} C${bend} ${y} ${bend} ${end} ${to} ${end}`
}
