// The paper edge's colour comes with the frame, from a design token the app resolves
// (triage row 2). The renderer reads no CSS.
import { describe, expect, it } from 'vitest';
import { registerBuiltinLayers } from '@/layers/builtin';
import { Canvas2DBackend } from '@/render/backends/canvas2d';
import { createDeltaDecoder, createDeltaEncoder } from '@/render/delta';
import type { SceneFrame } from '@/render/types';

registerBuiltinLayers();

function recordingCanvas() {
  const edges: unknown[] = [];
  const ctx = new Proxy({} as Record<string | symbol, unknown>, {
    get: (target, key) => {
      if (key in target) return target[key];
      if (key === 'strokeRect') return () => edges.push(target.strokeStyle);
      return () => {};
    },
    set: (target, key, value) => {
      target[key] = value;
      return true;
    },
  });
  return { canvas: { getContext: () => ctx, width: 0, height: 0 }, ctx, edges };
}

// every map has a grid; hidden, so these frames draw only the paper
const HIDDEN_GRID = {
  id: 'g',
  type: 'hexgrid',
  visible: false,
  state: { size: 20, orientation: 'pointy' },
};

const frame = (paperEdge?: string): SceneFrame => ({
  size: { w: 400, h: 300 },
  pixelRatio: 1,
  paper: { size: { w: 1200, h: 750 }, color: '#ffffff' },
  camera: { x: 0, y: 0, zoom: 1 },
  layers: [{ id: 'p', type: 'paper', visible: true, state: { color: '#ffffff' } }, HIDDEN_GRID],
  palette: { terrain: {}, grid: { line: '#000000' } },
  paperEdge,
});

const screen = () => {
  const recording = recordingCanvas();
  const backend = new Canvas2DBackend();
  backend.init(recording.canvas as unknown as HTMLCanvasElement);
  return { backend, ...recording };
};

describe('the paper edge', () => {
  it('is stroked in the colour the frame carries', () => {
    const { backend, edges } = screen();
    backend.render(frame('rgb(1, 2, 3)'));
    expect(edges).toEqual(['rgb(1, 2, 3)']);
  });

  it('is not drawn without a colour', () => {
    const { backend, edges } = screen();
    backend.render(frame());
    expect(edges).toEqual([]);
  });

  it('is never drawn on an export', () => {
    const { backend, ctx, edges } = screen();
    const size = { w: 1200, h: 750 };
    backend.renderExport(
      ctx as unknown as CanvasRenderingContext2D,
      frame('rgb(1, 2, 3)'),
      size,
      size,
    );
    expect(edges).toEqual([]);
  });

  it('crosses to the worker, and a change of colour alone redraws', () => {
    const enc = createDeltaEncoder();
    const dec = createDeltaDecoder();
    const f = frame('black');
    const first = enc.encode(f);
    expect(first && dec.decode(first).paperEdge).toBe('black');
    expect(enc.encode(f)).toBeNull();
    const second = enc.encode({ ...f, paperEdge: 'grey' });
    expect(second && dec.decode(second).paperEdge).toBe('grey');
  });
});
