import { DefaultPalette } from '@/palettes/defaults';
import type { MapPalette, MapTerrain } from '@/palettes/types';

/** What a painted cell says about its terrain. A cell from before epic 26 has no `baseType`. */
export interface CellTerrain {
  terrainId?: string;
  baseType?: string;
}

/**
 * The palette terrain a cell draws as, in this order: its id; else the first terrain of its
 * base type; else, for an old cell whose id is itself a base type, the first of that type; else
 * the first plains. None when the palette has no plains either. The fill, a hex noise's colour,
 * the hatch marks and the fill tool's region all resolve here.
 */
export function resolveTerrain(
  palette: MapPalette | undefined,
  cell: CellTerrain,
): MapTerrain | undefined {
  const { terrains } = palette ?? DefaultPalette;
  const ofBase = (base: string | undefined) => terrains.find((t) => t.baseType === base);
  return (
    terrains.find((t) => t.id === cell.terrainId) ??
    ofBase(cell.baseType) ??
    ofBase(cell.terrainId) ??
    ofBase('plains')
  );
}

/** The fallback palette's plains, for a palette that resolves nothing. */
export const PLAINS_FILL = DefaultPalette.terrains.find((t) => t.id === 'plains')?.fill ?? '';

export function resolveCellFill(palette: MapPalette | undefined, cell: CellTerrain): string {
  return resolveTerrain(palette, cell)?.fill ?? PLAINS_FILL;
}
