// The brush: which terrain paint and fill lay down. Tool state, never in the document.
// Picked in the inspector's palette strip (epic 30), and held by its id (epic 26).
import { createStore, useStore } from '@preset.nz/app-kit/core';
import type { TerrainCategory } from '@/palettes/types';

export const TERRAINS: TerrainCategory[] = ['water', 'plains', 'forest', 'hills', 'mountains'];

export interface BrushTerrain {
  /** The palette terrain picked. */
  id: string;
  /** Its base type, for a palette that lacks the id. */
  baseType: TerrainCategory;
}

const store = createStore<BrushTerrain>({ id: 'plains', baseType: 'plains' });

/**
 * The terrain the brush paints with from `terrains`: the one picked, else the palette's first
 * of its base type, else its first. The pick is kept, so going back to its palette finds it.
 */
export function brushIn(terrains: readonly BrushTerrain[], picked: BrushTerrain): string | null {
  const own =
    terrains.find((t) => t.id === picked.id) ??
    terrains.find((t) => t.baseType === picked.baseType) ??
    terrains[0];
  return own?.id ?? null;
}

export const brush = {
  picked: store.get,
  set: ({ id, baseType }: BrushTerrain) => store.set({ id, baseType }),
  subscribe: store.subscribe,
  use: () => useStore(store),
};
