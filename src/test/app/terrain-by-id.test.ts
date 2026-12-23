// Cells hold their terrain (epic 26): how a cell resolves to a palette terrain, and that the
// fill, the hatch marks and the fill tool's region agree about it.
import { describe, expect, it } from 'vitest';
import { mapPalette, type RowSource } from '@/app/scene/frame';
import { decodeChunk } from '@/app/scene/voxels';
import { FreeformAdapter } from '@/layers/adapters/freeform-hex';
import type { RenderEnv } from '@/layers/types';
import { resolveCellFill, resolveTerrain } from '@/palettes/terrain-fill';
import type { MapPalette } from '@/palettes/types';
import older from '../data/sallow-fen-before-terrain-ids.campaign?raw';

const palette: MapPalette = {
  terrains: [
    { id: 'steppe', baseType: 'plains', fill: '#111111' },
    { id: 'brine', baseType: 'water', fill: '#222222' },
    { id: 'sump', baseType: 'water', fill: '#333333' },
    { id: 'salt', baseType: 'plains', fill: '#444444' },
    // a terrain whose id is a base type name, and not the first of that type
    { id: 'scree', baseType: 'hills', fill: '#555555' },
    { id: 'hills', baseType: 'hills', fill: '#666666' },
  ],
  grid: { line: '#000000' },
};
const idOf = (terrainId?: string, baseType?: string) =>
  resolveTerrain(palette, { terrainId, baseType })?.id;

describe('resolving a painted cell', () => {
  it('takes its id when the palette has it, whatever its base type says', () => {
    expect(idOf('sump', 'water')).toBe('sump');
    expect(idOf('salt', 'water')).toBe('salt');
    expect(idOf('hills')).toBe('hills');
  });

  // which terrain that is, is Rust's rule (`terrain.rs`); the webview reads its table
  it('else takes what Rust says stands for it', () => {
    const told = { ...palette, stands: { 'blood-mires|water': 'brine', '|': 'steppe' } };
    const id = (terrainId?: string, baseType?: string) =>
      resolveTerrain(told, { terrainId, baseType })?.id;
    expect(id('blood-mires', 'water')).toBe('brine');
    expect(id()).toBe('steppe');
    expect(id('sump', 'water')).toBe('sump');
  });

  it('else the fallback’s plains fill, with nothing told', () => {
    expect(idOf('blood-mires')).toBeUndefined();
    expect(resolveCellFill(palette, { terrainId: 'doom-crags' })).toBe('#d8d8d8');
  });

  it('draws two terrains of one base type in their own colours', () => {
    const fills: string[] = [];
    const ctx = {
      fillStyle: '',
      globalAlpha: 1,
      save() {},
      restore() {},
      beginPath() {},
      moveTo() {},
      lineTo() {},
      closePath() {},
      fill() {
        fills.push(String(ctx.fillStyle));
      },
    };
    const env = {
      size: { w: 200, h: 200 },
      grid: { size: 24, orientation: 'pointy' },
      palette,
    } as RenderEnv;
    const cells = {
      '0,0': { terrainId: 'brine', baseType: 'water' },
      '1,0': { terrainId: 'sump', baseType: 'water' },
    };
    FreeformAdapter.drawMain?.(
      ctx as unknown as CanvasRenderingContext2D,
      { cells, opacity: 1 },
      env,
    );
    expect(fills).toEqual(['#222222', '#333333']);
  });
});

describe('a campaign painted before terrain ids', () => {
  interface Node {
    path: string;
    id: string;
    type: string;
    values?: Record<string, unknown>;
    refs?: Record<string, { node: string }>;
  }
  const nodes = (JSON.parse(older) as { nodes: Node[] }).nodes;
  const rows: RowSource = {
    node: (id) => nodes.find((n) => n.id === id),
    nodeAt: (path) => nodes.find((n) => n.path === path),
  };

  it('draws each cell as the first terrain of the base type it names', () => {
    const map = nodes.find((n) => n.type === 'map');
    const bare = mapPalette(rows, map?.id ?? null, null);
    const stands = Object.fromEntries(
      ['water', 'plains', 'forest', 'hills', 'mountains'].flatMap((base) => {
        const first = bare.terrains.find((t) => t.baseType === base);
        return first && first.id !== base ? [[`${base}|`, first.id]] : [];
      }),
    );
    const theme = { ...bare, stands };
    const drawn = new Map<string, string>();
    for (const chunk of nodes.filter((n) => n.type === 'chunk')) {
      const cells = decodeChunk(chunk.path.split('/').pop() ?? '', chunk.values?.voxels);
      for (const cell of Object.values(cells)) {
        expect(cell.baseType).toBeUndefined();
        drawn.set(cell.terrainId ?? '', resolveCellFill(theme, cell));
      }
    }
    // Doom Forge's colours, as they drew when a cell was coloured by base type
    expect(Object.fromEntries(drawn)).toEqual({
      water: '#8b0000',
      plains: '#d8d8d8',
      forest: '#696969',
      hills: '#0c0c0c',
      mountains: '#ffff00',
    });
  });
});
