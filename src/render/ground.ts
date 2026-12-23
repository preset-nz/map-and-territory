// Ink on dark (epic 30 story 4a): where the ground is one of the setting's marked terrains, ink
// takes the other colour. The ground is the topmost visible fill at a point, read off the same
// shapes the layers fill, so it follows a coast's smooth line. It is painted as a mask: marked
// fills cover, unmarked fills erase, unpainted paper is unmarked.
import { type CoastState, drawFills } from '@/layers/adapters/coast';
import { traceHexPath } from '@/layers/adapters/freeform-hex';
import { getLayerType } from '@/layers/registry';
import type { RenderEnv } from '@/layers/types';
import { toPoint } from '@/lib/hex/layout';
import { layerKey } from '@/render/keys';
import type { SceneFrame, SceneLayer } from '@/render/types';

type Ctx = CanvasRenderingContext2D;

const canvasCtx = (w: number, h: number): Ctx =>
  new OffscreenCanvas(Math.max(1, w), Math.max(1, h)).getContext('2d') as unknown as Ctx;

interface Cells {
  q: number[];
  r: number[];
}

/** Whether a layer fills ground the mask reads: `paintMask` paints these and no others. */
function fillsGround(l: SceneLayer): boolean {
  if (!l.visible || l.pass === 'over-grid' || l.pass === 'line') return false;
  const state = l.state as unknown as Record<string, unknown>;
  if (l.type === 'freeform') return !state.coasted;
  if (l.type === 'hex-noise') return state.mode === 'paint' && !!state.cells;
  return l.type === 'coast' || l.type === 'terrain-edge' || l.type === 'image';
}

/** Whether a layer draws differently by the ground under it (it asks `RenderEnv.ground`). */
export function readsGround(l: SceneLayer): boolean {
  if (!l.visible) return false;
  const state = l.state as unknown as Record<string, unknown>;
  if (l.type === 'hexgrid' || l.type === 'locations') return true;
  if (l.type === 'hatch') return state.ink === 'grid';
  // a coast's waves; its fills never ask
  if (l.type === 'coast' || l.type === 'terrain-edge')
    return l.pass !== 'fills' && !!(state as unknown as CoastState).shape?.ripples?.length;
  return false;
}

/**
 * What the ground is made of, whatever the camera: the marks, the grid and paper the fills are
 * traced on, the images that have arrived (`resources`) and each filling layer's invalidation
 * key. Empty when the setting marks nothing.
 */
export function groundKey(frame: SceneFrame, env: RenderEnv, resources = 0): string {
  if (!frame.ground) return '';
  const { size, orientation } = env.grid;
  const head = [resources, env.size.w, env.size.h, size, orientation, ...frame.ground.marked];
  const fills = frame.layers
    .filter(fillsGround)
    .map((l) => `${l.type}:${l.pass ?? ''}:${layerKey(l.type, l.state)}`);
  return `${head.join()}\n${fills.join('\n')}`;
}

/** Labels whose answers are kept before they are asked afresh. */
const MAX_ANSWERS = 20_000;

/**
 * What a ground keeps between frames, one entry of each: the mask at paper size with the labels'
 * answers, the mask at the target's pixels and the scratch beside it.
 */
export class GroundCache {
  paper: { key: string; data: Uint8ClampedArray; answers: Map<string, boolean> } | null = null;
  mask: { key: string; ctx: Ctx } | null = null;
  scratch: Ctx | null = null;

  /** Lets the pixels go: the document closed, or its setting marks nothing. */
  release() {
    this.paper = null;
    this.mask = null;
    this.scratch = null;
  }
}

/** A canvas of `w` by `h`, `kept` itself when it is that size already, as it was left. */
function sized(kept: Ctx | null | undefined, w: number, h: number): Ctx {
  return kept && kept.canvas.width === w && kept.canvas.height === h ? kept : canvasCtx(w, h);
}

/** Back to an empty canvas with nothing set on it but the identity transform. */
function wipe(ctx: Ctx) {
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.globalCompositeOperation = 'source-over';
  ctx.clearRect(0, 0, ctx.canvas.width, ctx.canvas.height);
}

/** Paints the mask: `frame`'s fills bottom up, in `ctx`'s own transform. */
function paintMask(ctx: Ctx, frame: SceneFrame, env: RenderEnv, marked: ReadonlySet<string>) {
  const { size, orientation } = env.grid;
  const layout = { size, orientation, origin: { x: env.size.w / 2, y: env.size.h / 2 } };
  const set = (id: string | undefined) => {
    ctx.globalCompositeOperation =
      id !== undefined && marked.has(id) ? 'source-over' : 'destination-out';
    ctx.fillStyle = '#000000';
  };
  const hex = (q: number, r: number) => traceHexPath(ctx, toPoint({ q, r }, layout), layout);
  for (const l of frame.layers.filter(fillsGround)) {
    const state = l.state as unknown as Record<string, unknown>;
    ctx.save();
    if (l.type === 'freeform') {
      const cells = Object.entries(state.cells as Record<string, { terrainId?: string }>);
      for (const on of [false, true]) {
        ctx.beginPath();
        let id: string | undefined;
        for (const [key, cell] of cells) {
          if (marked.has(cell.terrainId ?? '') !== on) continue;
          id = cell.terrainId;
          const [q, r] = key.split(',').map(Number) as [number, number];
          hex(q, r);
        }
        set(id);
        ctx.fill();
      }
    } else if (l.type === 'hex-noise') {
      const cells = state.cells as Cells;
      ctx.beginPath();
      for (const [i, q] of cells.q.entries()) hex(q, cells.r[i]!);
      set(state.terrain as string);
      ctx.fill();
    } else if (l.type === 'coast' || l.type === 'terrain-edge') {
      const coast = state as unknown as CoastState;
      drawFills(ctx, coast, env, (i) =>
        set(i === null ? undefined : coast.shape?.fills[i]?.terrainId),
      );
    } else {
      ctx.globalCompositeOperation = 'destination-out';
      getLayerType(l.type)?.adapter.drawMain?.(ctx, state, env);
    }
    ctx.restore();
  }
}

/**
 * What adapters ask about the ground under them (`RenderEnv.ground`). `key` is the frame's
 * `groundKey`; a mask `cache` holds under it is used again.
 */
export function groundEnv(
  frame: SceneFrame,
  env: RenderEnv,
  cache = new GroundCache(),
  key = groundKey(frame, env),
): NonNullable<RenderEnv['ground']> | undefined {
  const ground = frame.ground;
  if (!ground || typeof OffscreenCanvas === 'undefined') return undefined;
  const marked = new Set(ground.marked);
  const w = Math.ceil(env.size.w);
  const h = Math.ceil(env.size.h);

  // the mask at one pixel per paper px, so a label's answer doesn't change with zoom or export
  const paperMask = () => {
    if (cache.paper?.key !== key) {
      // read back at once, so kept off the GPU
      const m = new OffscreenCanvas(w, h).getContext('2d', {
        willReadFrequently: true,
      }) as unknown as Ctx;
      paintMask(m, frame, { ...env, deviceScale: 1 }, marked);
      cache.paper = { key, data: m.getImageData(0, 0, w, h).data, answers: new Map() };
    }
    return cache.paper;
  };

  const covered = (paper: Uint8ClampedArray, x: number, y: number) => {
    const px = Math.floor(x);
    const py = Math.floor(y);
    return px >= 0 && py >= 0 && px < w && py < h && paper[(py * w + px) * 4 + 3]! > 127;
  };

  return {
    ink: ground.ink,
    isDark(x, y, width, height) {
      const { data, answers } = paperMask();
      const at = `${x},${y},${width},${height}`;
      let dark = answers.get(at);
      if (dark === undefined) {
        let hits = 0;
        for (let i = 0; i < 7; i++)
          for (let j = 0; j < 5; j++)
            if (covered(data, x + ((i + 0.5) / 7) * width, y + ((j + 0.5) / 5) * height)) hits++;
        dark = hits * 2 > 35;
        if (answers.size >= MAX_ANSWERS) answers.clear();
        answers.set(at, dark);
      }
      return dark;
    },
    tint(ctx, draw) {
      const { width, height } = ctx.canvas;
      const t = ctx.getTransform();
      const at = `${width},${height},${t.a},${t.b},${t.c},${t.d},${t.e},${t.f},${ground.ink},${key}`;
      if (cache.mask?.key !== at) {
        const m = sized(cache.mask?.ctx, width, height);
        wipe(m);
        m.setTransform(t);
        paintMask(m, frame, env, marked);
        m.setTransform(1, 0, 0, 1, 0, 0);
        m.globalCompositeOperation = 'source-in';
        m.fillStyle = ground.ink;
        m.fillRect(0, 0, width, height);
        cache.mask = { key: at, ctx: m };
      }
      const scratch = sized(cache.scratch, width, height);
      cache.scratch = scratch;
      wipe(scratch);
      scratch.setTransform(t);
      scratch.save();
      draw(scratch);
      scratch.restore();
      scratch.setTransform(1, 0, 0, 1, 0, 0);
      scratch.globalCompositeOperation = 'source-atop';
      scratch.drawImage(cache.mask.ctx.canvas, 0, 0);
      scratch.globalCompositeOperation = 'source-over';
      ctx.save();
      ctx.setTransform(1, 0, 0, 1, 0, 0);
      ctx.drawImage(scratch.canvas, 0, 0);
      ctx.restore();
    },
  };
}
