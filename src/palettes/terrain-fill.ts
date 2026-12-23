import { DefaultPalette } from '@/palettes/defaults';
import type { MapPalette, MapTerrain } from '@/palettes/types';

/** What a painted cell says about its terrain. A cell from before epic 26 has no `baseType`. */
export interface CellTerrain {
  terrainId?: string;
  baseType?: string;
}

/**
 * The palette terrain a cell draws as: its id, else what Rust says stands for it (the one rule
 * is `terrain.rs`: base type, then an old base-type id, then plains). None when the palette has
 * neither. The fill, a hex noise's colour, the hatch marks and the fill tool all resolve here.
 */
export function resolveTerrain(
  palette: MapPalette | undefined,
  cell: CellTerrain,
): MapTerrain | undefined {
  const { terrains, stands } = palette ?? DefaultPalette;
  const byId = (id: string | undefined) => terrains.find((t) => t.id === id);
  const stand = stands?.[`${cell.terrainId ?? ''}|${cell.baseType ?? ''}`] ?? stands?.['|'];
  return byId(cell.terrainId) ?? byId(stand);
}

/** The fallback palette's plains, for a palette that resolves nothing. */
export const PLAINS_FILL = DefaultPalette.terrains.find((t) => t.id === 'plains')?.fill ?? '';

export function resolveCellFill(palette: MapPalette | undefined, cell: CellTerrain): string {
  return resolveTerrain(palette, cell)?.fill ?? PLAINS_FILL;
}
