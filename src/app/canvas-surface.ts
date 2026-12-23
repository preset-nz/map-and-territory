// The render surface: the canvas element, the worker service, the buffer's size and the frames
// drawn from the document mirror.
import { splashReady } from '@preset.nz/app-kit';
import type { useMirror } from '@preset.nz/pom';
import { paperView } from '@/render/geometry';
import RenderService from '@/render/service';
import type { SceneFrame } from '@/render/types';
import { bufferFor, sizeCanvas } from './canvas-buffer';
import { createFrameBuilder, type FrameBuilder } from './scene/frame';
import { onThemeChange, paperEdgeColour } from './scene/paper-edge';
import { tauriTextureLoader } from './scene/textures';
import { activeMapId, selection } from './selection';
import { outlineDraft } from './tools/outline';
import { camera } from './view/camera';

export interface RenderSurface {
  service: RenderService;
  /** The frame last built for the screen; null with no map or paper. */
  frame(): SceneFrame | null;
  /** A map's frame for export, without the camera or the tool preview; null before a first size. */
  printFrame(mapId: string): SceneFrame | null;
  /** Settles once the textures the frame names are loaded (or failed). */
  texturesReady(frame: SceneFrame): Promise<void>;
  /** Draws, and redraws on every change from here on. */
  start(): void;
  /** Ends the redraws; the renderer stays up until `destroy`. */
  stop(): void;
  destroy(): void;
}

/** Puts a canvas in `wrap` and hands it to a new worker; null when the worker can't take it. */
export function createRenderSurface(
  wrap: HTMLElement,
  mirror: ReturnType<typeof useMirror>,
): RenderSurface | null {
  // A canvas transfers to a worker once. StrictMode runs the host's effect twice in
  // development, so each run makes its own canvas rather than reusing a JSX one.
  const canvas = document.createElement('canvas');
  // its size comes from `canvas-buffer.ts`, never from the wrapper's
  canvas.className = 'absolute top-0 left-0 max-w-none';
  wrap.appendChild(canvas);
  const svc = new RenderService();
  // The launch splash gives way once the map has drawn its first real frame (a no-op after
  // the first call, and outside the Tauri window).
  svc.onFirstDraw = () => void splashReady();
  if (!svc.init(canvas, window.devicePixelRatio || 1)) {
    canvas.remove();
    return null;
  }

  // The builder's memo is per schema: a new document brings a new one.
  const textures = tauriTextureLoader(
    (path, bitmap) => svc.texture(path, bitmap),
    (path) => svc.dropTexture(path),
  );
  let schema = mirror.schema;
  let builder: FrameBuilder = createFrameBuilder(schema);
  let lastSize = { w: 0, h: 0, dpr: 0 };
  let buffer: { w: number; h: number } | null = null;
  let paperEdge = paperEdgeColour();
  let lastFrame: SceneFrame | null = null;
  // the last frame sent to the renderer, so a map or paper that goes away clears the canvas once
  let drawn: SceneFrame | null = null;

  const draw = () => {
    const size = { w: wrap.clientWidth, h: wrap.clientHeight };
    if (size.w < 1 || size.h < 1) return;
    const dpr = window.devicePixelRatio || 1;
    if (size.w !== lastSize.w || size.h !== lastSize.h || dpr !== lastSize.dpr) {
      buffer = bufferFor(buffer, size, { w: window.screen.width, h: window.screen.height });
      sizeCanvas(canvas, buffer, dpr);
      svc.resize(buffer);
      lastSize = { ...size, dpr };
    }
    if (mirror.schema !== schema) {
      schema = mirror.schema;
      builder = createFrameBuilder(schema);
    }
    lastFrame = builder.build(mirror, activeMapId(selection.get(), mirror), size, dpr, {
      preview: outlineDraft.get(),
      camera: camera.get(),
      paperEdge,
    });
    if (!lastFrame) {
      // no map (or no paper yet): the canvas is cleared and nothing else, no paper edge.
      // With the document read, that empty canvas is the first real frame: an Untitled
      // campaign opens with no map, and the splash must not wait for one.
      if (mirror.ready) void splashReady();
      if (drawn && drawn.layers.length > 0) {
        drawn = { ...drawn, layers: [] };
        svc.render(drawn);
      }
      return;
    }
    drawn = lastFrame;
    // the camera is clamped to the paper, in paper px: its size is the projection's
    camera.setPaper(paperView(size, lastFrame.paper.size).size);
    textures.want(lastFrame);
    svc.render(lastFrame);
  };

  // A texture file that was missing is tried again when the window regains focus, so putting
  // it back brings the texture without a reopen (epic 18 story 3).
  const refocus = () => {
    if (textures.retryMissing()) draw();
  };
  let unwatch = () => {};

  return {
    service: svc,
    frame: () => lastFrame,
    printFrame(mapId) {
      if (lastSize.w < 1 || lastSize.h < 1) return null;
      const size = { w: lastSize.w, h: lastSize.h };
      return builder.build(mirror, mapId, size, lastSize.dpr, { print: true });
    },
    texturesReady: (frame) => textures.ready(frame),
    start() {
      const observer = new ResizeObserver(draw);
      observer.observe(wrap);
      const unsubscribe = mirror.subscribe(draw);
      const unselect = selection.subscribe(draw);
      const undraft = outlineDraft.subscribe(draw);
      const uncamera = camera.subscribe(draw);
      const untheme = onThemeChange(() => {
        paperEdge = paperEdgeColour();
        draw();
      });
      draw();
      window.addEventListener('focus', refocus);
      unwatch = () => {
        window.removeEventListener('focus', refocus);
        unsubscribe();
        unselect();
        undraft();
        uncamera();
        untheme();
        observer.disconnect();
      };
    },
    stop: () => unwatch(),
    destroy() {
      svc.destroy();
      canvas.remove();
    },
  };
}
