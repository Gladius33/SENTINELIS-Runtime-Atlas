import type { GraphSnapshot } from './types'
export type SnapshotSource = {
  graph: GraphSnapshot
  origin: 'discovery' | 'import' | 'synthetic'
  text: string
  digest: string
  loadedAt: string
}
export function identify(value: unknown, origin: SnapshotSource['origin']): Promise<SnapshotSource>
export function snapshotText(value: unknown): string
export function sha256(bytes: BufferSource): Promise<string>
