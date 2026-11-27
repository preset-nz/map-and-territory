// The hatch kernel (epic 35 story 3b): crates/map-and-territory-hatch as wasm, loaded once by the
// render worker. Plain exports over a shared buffer, no wasm-bindgen (the ABI of
// packages/modifiers/wasm-check). Pure: bytes in, no Tauri, no fetch; the worker brings the bytes.

/** The patterns, by the codes the kernel reads. */
export const PATTERN_CODES = { lines: 0, dashes: 1, crosses: 2, stipple: 3 } as const;
export type KernelPattern = keyof typeof PATTERN_CODES;

/** One style as the kernel takes it: spacing in paper px, the angle in degrees. */
export interface KernelParams {
  pattern: KernelPattern;
  layers: number;
  spacing: number;
  angle: number;
  weight: number;
  pen: number;
  crossSize: number;
  crossAspect: number;
  jitter: number;
  seed: number;
}

/** Raster pixel to paper: `paper = origin + pixel / scale` (`Frame` in preset-modifiers). */
export interface KernelFrame {
  origin: [number, number];
  scale: number;
}

const PARAMS = 13;

interface Exports {
  memory: WebAssembly.Memory;
  alloc(bytes: number): number;
  free(ptr: number, bytes: number): void;
  hatch(t: number, w: number, h: number, params: number, out: number, marks: number): number;
  tone_margin(params: number, scale: number): number;
}

/** Grow-only scratch: one wasm allocation that is replaced when a call needs more. */
class Scratch {
  ptr = 0;
  bytes = 0;
  constructor(private ex: Exports) {}
  get(bytes: number): number {
    if (bytes > this.bytes) {
      if (this.ptr) this.ex.free(this.ptr, this.bytes);
      this.bytes = Math.max(bytes, 1024);
      this.ptr = this.ex.alloc(this.bytes);
    }
    return this.ptr;
  }
}

export interface HatchKernel {
  /**
   * Hatches `tone` (w x h, 0 white to 1 black) and returns the ink coverage in 0..1. `frame`
   * places the raster on the paper, so a crop given its own frame equals the same pixels of the
   * full render (give it `toneMargin` pixels of the full tone around what must be exact).
   */
  run(
    tone: Float32Array,
    w: number,
    h: number,
    params: KernelParams,
    frame: KernelFrame,
  ): Float32Array;
  /**
   * `run` that also returns the mark id of every pixel (u32, never 0 where a mark inks) when
   * `withMarks`; `marks` is null otherwise and the kernel is not asked for them.
   */
  runMarked(
    tone: Float32Array,
    w: number,
    h: number,
    params: KernelParams,
    frame: KernelFrame,
    withMarks: boolean,
  ): { coverage: Float32Array; marks: Uint32Array | null };
  /** Raster pixels of tone a crop needs around the pixels it wants exact, at `scale`. */
  toneMargin(params: KernelParams, scale: number): number;
}

const paramArray = (p: KernelParams, f: KernelFrame) =>
  new Float64Array([
    PATTERN_CODES[p.pattern],
    p.layers,
    p.spacing,
    p.angle,
    p.weight,
    p.pen,
    p.crossSize,
    p.crossAspect,
    p.jitter,
    p.seed,
    f.origin[0],
    f.origin[1],
    f.scale,
  ]);

/** Instantiates the kernel from the wasm bytes. */
export async function loadHatchKernel(bytes: BufferSource): Promise<HatchKernel> {
  const { instance } = await WebAssembly.instantiate(bytes, {});
  const ex = instance.exports as unknown as Exports;
  const toneBuf = new Scratch(ex);
  const outBuf = new Scratch(ex);
  const paramBuf = new Scratch(ex);
  const markBuf = new Scratch(ex);

  // memory.buffer is read afresh each time: an alloc or a call can grow it
  const putParams = (p: KernelParams, f: KernelFrame): number => {
    const ptr = paramBuf.get(PARAMS * 8);
    new Float64Array(ex.memory.buffer, ptr, PARAMS).set(paramArray(p, f));
    return ptr;
  };

  const runMarked = (
    tone: Float32Array,
    w: number,
    h: number,
    params: KernelParams,
    frame: KernelFrame,
    withMarks: boolean,
  ) => {
    if (tone.length !== w * h) throw new Error('hatch tone is not w * h');
    const n = w * h;
    // allocate all first: an alloc can grow memory, so views are made after
    const tp = toneBuf.get(n * 4);
    const op = outBuf.get(n * 8);
    const mp = withMarks ? markBuf.get(n * 4) : 0;
    const pp = putParams(params, frame);
    new Float32Array(ex.memory.buffer, tp, n).set(tone);
    const f64 = ex.hatch(tp, w, h, pp, op, mp) === 1;
    const coverage = new Float32Array(n);
    if (f64) coverage.set(new Float64Array(ex.memory.buffer, op, n));
    else coverage.set(new Float32Array(ex.memory.buffer, op, n));
    const marks = withMarks ? new Uint32Array(ex.memory.buffer, mp, n).slice() : null;
    return { coverage, marks };
  };

  return {
    run: (tone, w, h, params, frame) => runMarked(tone, w, h, params, frame, false).coverage,
    runMarked,
    toneMargin(params, scale) {
      return ex.tone_margin(putParams(params, { origin: [0, 0], scale }), scale);
    },
  };
}

let kernel: HatchKernel | null = null;

/** The worker's kernel, once loaded; null until then (a hatch layer draws nothing). */
export const getHatchKernel = (): HatchKernel | null => kernel;
export const setHatchKernel = (k: HatchKernel | null) => {
  kernel = k;
};
