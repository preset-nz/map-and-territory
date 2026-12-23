import { getLayerType } from '@/layers/registry';
import type { RenderEnv } from '@/layers/types';
import { layerComposite } from '@/render/composite';
import { bitmapSize, paperView, visiblePaper } from '@/render/geometry';
import { gridEnv } from '@/render/grid-env';
import { GroundCache, groundEnv, groundKey } from '@/render/ground';
import { PrefixPlanner } from '@/render/prefixCache';
import type { RenderBackend, SceneFrame } from '@/render/types';

/** The visible titles' states, for the compass to keep clear of (`RenderEnv.titles`). */
const titlesOf = (frame: SceneFrame) =>
  frame.layers.filter((l) => l.type === 'title' && l.visible).map((l) => l.state);

export class Canvas2DBackend implements RenderBackend {
  private ctx: (CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D) | null = null;
  // where a layer with opacity or a blend mode is drawn before it is composited
  private scratch: OffscreenCanvas | null = null;
  // the composite of the layers below the one being edited, so a stroke redraws only from there up
  private prefix: OffscreenCanvas | null = null;
  private planner = new PrefixPlanner();
  /** Off for the reference render that checks the cache. */
  useCache = true;
  /** The camera has stood still (the worker's timer); layers that settle may then draw more. */
  settled = false;
  /** Draw the frame again after newer ones: a layer's work spread over frames. */
  requestRedraw: (() => void) | undefined;
  // decoded images layers refer to, the most recently set last
  private textures = new Map<string, ImageBitmap>();
  // places' icon masks, apart from the textures: one path can be both; null is a missing file
  private icons = new Map<string, ImageBitmap | null>();
  // bumped when a texture, an icon or the faces arrive: the planner redraws from layer 0 on a change
  private resources = 0;
  private ground = '';
  // the screen's ground masks, kept from frame to frame while what they are made of holds
  private groundCache = new GroundCache();

  // the bitmap's size is the worker's to set, never the backend's: setting it clears the canvas
  init(canvas: OffscreenCanvas | HTMLCanvasElement) {
    this.ctx = canvas.getContext('2d') as typeof this.ctx;

    // Reset canvas context state to ensure clean slate
    if (this.ctx) {
      this.ctx.setTransform(1, 0, 0, 1, 0, 0); // Reset transform matrix
      this.ctx.globalAlpha = 1;
      this.ctx.globalCompositeOperation = 'source-over';
      this.ctx.fillStyle = '#000000';
      this.ctx.strokeStyle = '#000000';
      this.ctx.lineWidth = 1;
      this.ctx.lineCap = 'butt';
      this.ctx.lineJoin = 'miter';
      this.ctx.miterLimit = 10;
    }
  }

  /** A decoded image for layers that refer to `id`. Keeps the newest eight. */
  setTexture(id: string, bitmap: ImageBitmap) {
    this.textures.get(id)?.close?.();
    this.textures.set(id, bitmap);
    this.resourcesChanged(); // a layer's pixels changed, its key did not
  }

  /** Lets an image go. The page decides which (`src/app/scene/textures.ts`): never one in use. */
  dropTexture(id: string) {
    this.textures.get(id)?.close?.();
    this.textures.delete(id);
  }

  /** A place's icon mask, or null when its file can't be read. */
  setIcon(path: string, bitmap: ImageBitmap | null) {
    this.icons.get(path)?.close?.();
    this.icons.set(path, bitmap);
    this.resourcesChanged();
  }

  dropIcon(path: string) {
    this.icons.get(path)?.close?.();
    this.icons.delete(path);
  }

  /** Something layers draw from arrived (a texture, the faces): the next frame draws whole. */
  resourcesChanged() {
    this.resources++;
  }

  render(frame: SceneFrame) {
    const ctx = this.ctx;
    if (!ctx) return;
    const { w: cw, h: ch } = frame.size;
    const dpr = frame.pixelRatio || 1;
    // Clear in device pixels with identity transform: the whole bitmap, which may be larger
    // than the view, or a bigger view's picture would show again when the window grows
    const device = bitmapSize(frame.size, dpr);
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(
      0,
      0,
      Math.max(ctx.canvas?.width || 0, device.w),
      Math.max(ctx.canvas?.height || 0, device.h),
    );
    // No map: the frame has no layers (a map always has its paper and grid), so the canvas
    // stays empty, with no paper edge.
    if (frame.layers.length === 0) {
      this.groundCache.release();
      return;
    }
    // Now draw in CSS pixels by applying dpr transform
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

    const view = paperView({ w: cw, h: ch }, frame.paper.size);
    const paperRect = view.rect;
    if (view.fit <= 0) return;
    const zoom = frame.camera.zoom || 1;

    // Clip to paper
    ctx.save();
    ctx.beginPath();
    ctx.rect(paperRect.x, paperRect.y, paperRect.w, paperRect.h);
    ctx.clip();
    // Origin at the paper's top-left, paper px scaled to fit the view, then the camera
    ctx.translate(paperRect.x, paperRect.y);
    ctx.scale(view.fit * zoom, view.fit * zoom);
    ctx.translate(-(frame.camera.x || 0), -(frame.camera.y || 0));

    // Build env and delegate drawing to adapters in array order (bottom -> top)
    const envLocal: RenderEnv = {
      zoom,
      pixelRatio: dpr,
      deviceScale: dpr * view.fit * zoom,
      size: view.size,
      titles: titlesOf(frame),
      paperRect,
      camera: frame.camera,
      palette: frame.palette,
      textures: this.textures,
      icons: this.icons,
      grid: gridEnv(frame),
      visible: visiblePaper(view.size, frame.camera),
      settled: this.settled,
      requestRedraw: this.requestRedraw,
      device,
    };

    // a mark or the other ink changing changes layers whose own state doesn't
    const ground = JSON.stringify(frame.ground ?? null);
    if (ground !== this.ground) {
      this.ground = ground;
      this.resourcesChanged();
    }
    if (!frame.ground) this.groundCache.release();
    // the ground the ink layers read, which a fill above one of them can change
    const under = groundKey(frame, envLocal, this.resources);
    envLocal.ground = groundEnv(frame, envLocal, this.groundCache, under);

    const plan = this.useCache
      ? this.planner.plan(frame, this.resources, under)
      : ({ reuse: 0, snapshotAt: null } as const);
    if (plan.reuse > 0 && this.prefix) {
      ctx.save();
      ctx.setTransform(1, 0, 0, 1, 0, 0); // the paper clip stays in force
      ctx.drawImage(this.prefix, 0, 0);
      ctx.restore();
    }

    const first = this.prefix ? plan.reuse : 0;
    this.drawLayers(ctx, frame, envLocal, device, first, plan.snapshotAt, () => {
      if (!this.scratch) this.scratch = new OffscreenCanvas(device.w, device.h);
      return this.scratch;
    });

    // the paper's edge is the host's chrome, drawn over every layer, in the app's colour
    if (frame.paperEdge) {
      ctx.save();
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.strokeStyle = frame.paperEdge;
      ctx.lineWidth = 3 / dpr; // 3 device px
      ctx.strokeRect(
        paperRect.x + ctx.lineWidth / 2,
        paperRect.y + ctx.lineWidth / 2,
        paperRect.w - ctx.lineWidth,
        paperRect.h - ctx.lineWidth,
      );
      ctx.restore();
    }

    ctx.restore();
  }

  /**
   * The map alone at print size (epic 07 story 3): paper space `logical` (the map's paper size,
   * story 6) scaled into `out` device px. Camera at 1x, no paper edge, no prefix cache; the
   * textures are the ones this backend already holds. Nothing drawn depends on the window: a
   * device pixel is `out.w / logical.w` paper px, whatever the screen's pixel ratio.
   */
  renderExport(
    ctx: CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D,
    frame: SceneFrame,
    logical: { w: number; h: number; trim?: number },
    out: { w: number; h: number },
  ) {
    const lw = Math.max(1, logical.w);
    const lh = Math.max(1, logical.h);
    const sx = out.w / lw;
    const sy = out.h / lh;
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(0, 0, out.w, out.h);
    ctx.save();
    ctx.setTransform(sx, 0, 0, sy, 0, 0);
    ctx.beginPath();
    ctx.rect(0, 0, lw, lh);
    ctx.clip();
    const camera = { x: 0, y: 0, zoom: 1 };
    const env: RenderEnv = {
      zoom: 1,
      pixelRatio: frame.pixelRatio || 1,
      deviceScale: sx,
      size: { ...logical, w: lw, h: lh },
      titles: titlesOf(frame),
      paperRect: { x: 0, y: 0, w: lw, h: lh },
      camera,
      palette: frame.palette,
      textures: this.textures,
      icons: this.icons,
      grid: gridEnv(frame),
      exporting: true,
      device: out,
    };
    env.ground = groundEnv(frame, env);
    // a scratch of its own, so the screen's is not grown to print size; dropped with the call
    let scratch: OffscreenCanvas | null = null;
    this.drawLayers(ctx, { ...frame, camera }, env, out, 0, null, () => {
      if (!scratch) scratch = new OffscreenCanvas(out.w, out.h);
      return scratch;
    });
    ctx.restore();
  }

  /**
   * The layers from `first` up, bottom to top. A layer with opacity or a blend mode is drawn
   * whole into the scratch (`device` px, the target's bitmap size) and composited once.
   */
  private drawLayers(
    ctx: CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D,
    frame: SceneFrame,
    env: RenderEnv,
    device: { w: number; h: number },
    first: number,
    snapshotAt: number | null,
    scratchCanvas: () => OffscreenCanvas,
  ) {
    for (let index = first; index < frame.layers.length; index++) {
      const l = frame.layers[index];
      if (index === snapshotAt) this.snapshot(ctx, device);
      if (!l.visible) continue;
      const type = getLayerType(l.type);
      const adapter = type?.adapter;
      const draw =
        l.pass === 'over-grid'
          ? adapter?.drawOverGrid
          : l.pass === 'line'
            ? adapter?.drawLine
            : l.pass === 'fills'
              ? adapter?.drawFills
              : adapter?.drawMain;
      if (typeof draw !== 'function') continue;
      const comp = layerComposite(l.state);
      if (!comp) {
        draw(ctx as CanvasRenderingContext2D, l.state as unknown, env);
        continue;
      }
      // Opacity and blend belong to the layer, not to each shape in it: draw it whole into
      // the scratch buffer, then composite that once.
      const { w, h } = device;
      const scratch = scratchCanvas();
      if (scratch.width !== w || scratch.height !== h) {
        scratch.width = w;
        scratch.height = h;
      }
      const sctx = scratch.getContext('2d');
      if (!sctx) continue;
      sctx.setTransform(1, 0, 0, 1, 0, 0);
      sctx.clearRect(0, 0, w, h);
      sctx.setTransform(ctx.getTransform());
      draw(sctx as unknown as CanvasRenderingContext2D, l.state as unknown, env);
      ctx.save();
      ctx.setTransform(1, 0, 0, 1, 0, 0); // the paper clip stays in force
      ctx.globalAlpha = comp.opacity;
      ctx.globalCompositeOperation = comp.operation;
      ctx.drawImage(scratch, 0, 0);
      ctx.restore();
    }
  }

  private snapshot(
    ctx: CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D,
    device: { w: number; h: number },
  ) {
    const { w, h } = device;
    if (!this.prefix) this.prefix = new OffscreenCanvas(w, h);
    if (this.prefix.width !== w || this.prefix.height !== h) {
      this.prefix.width = w;
      this.prefix.height = h;
    }
    const pctx = this.prefix.getContext('2d');
    if (!pctx) return;
    pctx.setTransform(1, 0, 0, 1, 0, 0);
    pctx.clearRect(0, 0, w, h);
    pctx.drawImage(ctx.canvas as CanvasImageSource, 0, 0);
    this.planner.snapshotTaken();
  }

  destroy() {
    this.prefix = null;
    this.ctx = null;
    this.scratch = null;
    this.groundCache.release();
  }
}
