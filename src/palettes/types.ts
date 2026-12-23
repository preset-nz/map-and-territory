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
  /**
   * What a painted `terrainId|baseType` whose id isn't above draws as, by terrain id: Rust's
   * answer (`terrain.rs`), carried here so every fill reads it.
   */
  stands?: Record<string, string>;
}
