import type { MapPalette } from '@/palettes/types';

/** Doom Forge, the first built-in setting, for frames drawn before the document's palette arrives. */
export const DefaultPalette: MapPalette = {
  // the ids are the base types: with no palette at all, those are the terrains (Rust too)
  terrains: [
    { id: 'water', baseType: 'water', fill: '#8B0000', label: 'Blood Mires' },
    { id: 'plains', baseType: 'plains', fill: '#d8d8d8', label: 'Bone Fields' },
    { id: 'forest', baseType: 'forest', fill: '#696969', label: 'Ash Thickets' },
    { id: 'hills', baseType: 'hills', fill: '#0C0C0C', label: 'Iron Graves' },
    { id: 'mountains', baseType: 'mountains', fill: '#FFFF00', label: 'Doom Crags' },
  ],
  grid: { line: '#333333' },
};
