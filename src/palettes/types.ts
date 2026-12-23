export type TerrainCategory = 'water' | 'plains' | 'forest' | 'hills' | 'mountains';

export interface MapTerrain {
  id: string;
  baseType: TerrainCategory;
  fill: string;
  label?: string;
}

export interface MapPalette {
  /** Every terrain, in palette order. */
  terrains: MapTerrain[];
  grid: { line: string };
}
