// Hatch (epic 35): pen marks over the hexes painted on the layer's source freeform layer. The
// kind, its values and the style each terrain hatches in are Rust's (`hatch.rs`); the frame
// projection carries the style table. Story 3a registers the kind and draws nothing; the
// drawing, in the render worker, is story 3b.
import type { LayerAdapter } from '@/layers/types';

/** The patterns the kernel draws. */
export type HatchPattern = 'lines' | 'dashes' | 'stipple' | 'crosses';

/** How one terrain hatches, as Rust's `HatchStyle` mirrors it. Spacing is a fraction of the hex size. */
export interface HatchStyle {
  pattern: HatchPattern;
  layers: number;
  angle: number;
  spacing: number;
  weight: number;
  pen: number;
  crossSize: number;
  crossAspect: number;
  jitter: number;
  seed: number;
  tone: number;
}

/** The style table in the projection: palette node id, then terrain id. */
export type HatchStyles = Record<string, Record<string, HatchStyle>>;

export interface HatchState {
  /** How far the ink moves from the hex colour; negative is darker. */
  inkShade?: number;
  /** How close the marks sit; 1 is the terrain's own spacing. */
  density?: number;
}

export const HatchAdapter: LayerAdapter<HatchState> = {
  title: 'Hatch',
  drawMain() {
    // drawn in story 3b
  },
  getInvalidationKey(state) {
    return `${state.inkShade ?? -0.2}|${state.density ?? 1}`;
  },
  serialize(state) {
    return { inkShade: state.inkShade ?? -0.2, density: state.density ?? 1 };
  },
  deserialize(raw) {
    const base = (raw ?? {}) as Partial<HatchState>;
    return { inkShade: base.inkShade ?? -0.2, density: base.density ?? 1 };
  },
};

export const HatchType = {
  id: 'hatch',
  title: 'Hatch',
  defaultState: { inkShade: -0.2, density: 1 },
  adapter: HatchAdapter,
  policy: { canDelete: true, canDuplicate: true },
} as const;
