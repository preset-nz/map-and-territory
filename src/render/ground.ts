// Ink on dark (epic 30 story 4a): where the ground is one of the setting's marked terrains, ink
// takes the other colour. The ground is the topmost visible fill at a point, read off the same
// shapes the layers fill, so it follows a coast's smooth line. It is painted as a mask: marked
// fills cover, unmarked fills erase, unpainted paper is unmarked.
import { type CoastState, drawFills } from '@/layers/adapters/coast';
import { traceHexPath } from '@/layers/adapters/freeform-hex';
import { getLayerType } from '@/layers/registry';
import type { RenderEnv } from '@/layers/types';
import { toPoint } from '@/lib/hex/layout';
import type { SceneFrame } from '@/render/types';

type Ctx = CanvasRenderingContext2D;

const canvasCtx = (w: number, h: number): Ctx =>
  new OffscreenCanvas(Math.max(1, w), Math.max(1, h)).getContext('2d') as unknown as Ctx;

interface Cells {
  q: number[];
  r: number[];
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
  for (const l of frame.layers) {
    if (!l.visible || l.pass === 'over-grid' || l.pass === 'line') continue;
    const state = l.state as unknown as Record<string, unknown>;
    ctx.save();
    if (l.type === 'freeform' && !state.coasted) {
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
    } else if (l.type === 'hex-noise' && state.mode === 'paint' && state.cells) {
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
    } else if (l.type === 'image') {
      ctx.globalCompositeOperation = 'destination-out';
      getLayerType(l.type)?.adapter.drawMain?.(ctx, state, env);
    }
    ctx.restore();
  }
}

/** What adapters ask about the ground under them (`RenderEnv.ground`). */
export function groundEnv(
  frame: SceneFrame,
  env: RenderEnv,
): NonNullable<RenderEnv['ground']> | undefined {
  const ground = frame.ground;
  if (!ground || typeof OffscreenCanvas === 'undefined') return undefined;
  const marked = new Set(ground.marked);
  // the mask in the other ink at the target's own pixels, and a scratch beside it
  let mask: { key: string; ctx: Ctx } | null = null;
  let scratch: Ctx | null = null;
  // the mask at one pixel per paper px, so a label's answer doesn't change with zoom or export
  let paper: Uint8ClampedArray | null = null;
  const w = Math.ceil(env.size.w);
  const h = Math.ceil(env.size.h);

  const covered = (x: number, y: number) => {
    if (!paper) {
      const m = canvasCtx(w, h);
      paintMask(m, frame, { ...env, deviceScale: 1 }, marked);
      paper = m.getImageData(0, 0, w, h).data;
    }
    const px = Math.floor(x);
    const py = Math.floor(y);
    return px >= 0 && py >= 0 && px < w && py < h && paper[(py * w + px) * 4 + 3]! > 127;
  };

  return {
    ink: ground.ink,
    isDark(x, y, width, height) {
      let hits = 0;
      for (let i = 0; i < 7; i++)
        for (let j = 0; j < 5; j++)
          if (covered(x + ((i + 0.5) / 7) * width, y + ((j + 0.5) / 5) * height)) hits++;
      return hits * 2 > 35;
    },
    tint(ctx, draw) {
      const { width, height } = ctx.canvas;
      const t = ctx.getTransform();
      const key = `${width},${height},${t.a},${t.d},${t.e},${t.f}`;
      if (mask?.key !== key) {
        const m = canvasCtx(width, height);
        m.setTransform(t);
        paintMask(m, frame, env, marked);
        m.setTransform(1, 0, 0, 1, 0, 0);
        m.globalCompositeOperation = 'source-in';
        m.fillStyle = ground.ink;
        m.fillRect(0, 0, width, height);
        mask = { key, ctx: m };
      }
      if (!scratch || scratch.canvas.width !== width || scratch.canvas.height !== height)
        scratch = canvasCtx(width, height);
      scratch.setTransform(1, 0, 0, 1, 0, 0);
      scratch.clearRect(0, 0, width, height);
      scratch.setTransform(t);
      scratch.save();
      draw(scratch);
      scratch.restore();
      scratch.setTransform(1, 0, 0, 1, 0, 0);
      scratch.globalCompositeOperation = 'source-atop';
      scratch.drawImage(mask.ctx.canvas, 0, 0);
      scratch.globalCompositeOperation = 'source-over';
      ctx.save();
      ctx.setTransform(1, 0, 0, 1, 0, 0);
      ctx.drawImage(scratch.canvas, 0, 0);
      ctx.restore();
    },
  };
}
