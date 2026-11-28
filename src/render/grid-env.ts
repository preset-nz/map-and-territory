import type { RenderEnv } from '@/layers/types';
import type { SceneFrame } from '@/render/types';

/**
 * The hex grid's size and orientation, from the frame's hexgrid layer, for every layer to draw
 * on. A map always has one hexgrid (its kind's check) and the frame builder returns no frame
 * without it, so this is never absent.
 */
export function gridEnv(frame: SceneFrame): RenderEnv['grid'] {
  const st = frame.layers.find((l) => l.type === 'hexgrid')?.state as Record<string, unknown>;
  return { size: st.size as number, orientation: st.orientation as 'pointy' | 'flat' };
}
