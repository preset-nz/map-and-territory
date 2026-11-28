import { createHexLayout, hexPath, offsetCenter } from '@/layers/hex-utils';
import type { LayerAdapter } from '@/layers/types';
import { resolveTerrainFill } from '@/palettes/terrain-fill';

/**
 * The hexes a Hex Noise layer covers, derived in Rust (`noise.rs`, carried by the frame's
 * projection): hex `i` is axial `(q[i], r[i])` with the noise's value `v[i]` after gamma. The
 * adapter never works the noise out; `key` changes when the seed, frequency, offsets, gamma,
 * thresholds, paper or grid do.
 */
export interface NoiseCells {
  key: string;
  q: number[];
  r: number[];
  v: number[];
  /**
   * The setting terrain id a paint-mode layer paints, resolved in Rust (`noise::terrain_of`): the
   * layer's own, or the setting's first when it names none. A hatch layer reads it too.
   */
  terrain?: string;
}

export interface HexNoiseState {
  seed: string | number;
  frequency: number; // scale applied to axial coords
  offsetX: number;
  offsetY: number;
  intensity: number; // 0..1 multiplier
  gamma: number; // >0 contrast curve
  min: number; // 0..1 lower threshold (transparent below)
  max: number; // 0..1 upper threshold (transparent above)
  mode?: 'shape' | 'paint';
  /** The setting terrain painted in paint mode; empty paints the setting's first. */
  terrain?: string;
  /** Absent until the mirror has the projection: nothing is drawn for that frame. */
  cells?: NoiseCells;
}

export const HexNoiseAdapter: LayerAdapter<HexNoiseState> = {
  title: 'Hex Noise',
  drawMain(ctx, state, env) {
    const gridSize = Math.max(4, env.grid?.size ?? 16);
    const orientation: 'pointy' | 'flat' = env.grid?.orientation === 'flat' ? 'flat' : 'pointy';
    const cells = state.cells;
    if (!cells) return;
    // the grey is the drawing's (a hatch reads the value, not the grey)
    const intensity = Math.max(0, Math.min(1, Number(state.intensity ?? 1)));
    const mode = (state.mode as 'shape' | 'paint' | undefined) ?? 'shape';
    // Paint mode: the terrain's colour from the setting
    const fill = mode === 'paint' ? resolveTerrainFill(env.palette, state.terrain) : '';

    const layout = createHexLayout(gridSize, orientation);
    const centre = { x: env.size.w / 2, y: env.size.h / 2 };
    for (let i = 0; i < cells.v.length; i++) {
      const at = offsetCenter(
        { q: cells.q[i] ?? 0, r: cells.r[i] ?? 0 },
        gridSize,
        orientation,
        centre,
      );
      hexPath(ctx as CanvasRenderingContext2D, at, layout);
      if (mode === 'shape') {
        const g = Math.floor((cells.v[i] ?? 0) * 255 * intensity);
        ctx.fillStyle = `rgb(${g},${g},${g})`;
      } else {
        ctx.fillStyle = fill;
      }
      ctx.fill();
    }
  },
  getInvalidationKey(state) {
    return `hexnoise:${state.mode ?? ''}:${state.terrain ?? ''}:${state.seed ?? ''}:${state.frequency ?? ''}:${state.offsetX ?? ''}:${state.offsetY ?? ''}:${state.intensity ?? ''}:${state.gamma ?? ''}:${state.min ?? ''}:${state.max ?? ''}:${state.cells?.key ?? ''}`;
  },
  deserialize(raw) {
    const base = typeof raw === 'object' && raw ? (raw as Partial<HexNoiseState>) : {};
    return {
      seed: base.seed ?? 'seed',
      frequency: base.frequency ?? 0.15,
      offsetX: base.offsetX ?? 0,
      offsetY: base.offsetY ?? 0,
      intensity: base.intensity ?? 1,
      gamma: base.gamma ?? 1,
      min: base.min ?? 0,
      max: base.max ?? 1,
      mode: base.mode ?? 'shape',
      terrain: base.terrain ?? '',
    };
  },
};

export const HexNoiseType = {
  id: 'hex-noise',
  title: 'Hex Noise',
  defaultState: {
    seed: 'seed',
    frequency: 0.15,
    offsetX: 0,
    offsetY: 0,
    intensity: 1,
    gamma: 1,
    min: 0,
    max: 1,
    mode: 'shape',
    terrain: '',
  },
  adapter: HexNoiseAdapter,
  policy: { canDelete: true, canDuplicate: true },
} as const;

// Properties schema is registered by the hex-noise plugin during activation.
