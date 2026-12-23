/// <reference lib="webworker" />

import { registerBuiltinLayers } from '@/layers/builtin';
import { getLayerType } from '@/layers/registry';
import { loadHatchKernel, setHatchKernel } from '@/lib/hatch-kernel';
import { Canvas2DBackend } from '@/render/backends/canvas2d';
import { createDeltaDecoder } from '@/render/delta';
import { renderExportPng } from '@/render/export';
import { loadFaces } from '@/render/faces';
import { bitmapSize } from '@/render/geometry';
import type { RenderMessage, SceneFrame } from '@/render/types';
// the hatch kernel (crates/map-and-territory-hatch), built by `just wasm`
import hatchWasmUrl from './wasm/hatch.wasm?url';

let backend: Canvas2DBackend | null = null;
let canvasRef: OffscreenCanvas | null = null;
let lastFrame: SceneFrame | null = null;
// the canvas element's CSS size (the `resize` message); the bitmap covers it
let buffer = { w: 0, h: 0 };
const decoder = createDeltaDecoder();
// the newest frame not yet drawn: a burst of pointer moves draws once
let pending: SceneFrame | null = null;
let scheduled = false;
// the first drawn frame is announced once, for the launch splash
let announcedDrawn = false;
// settles (never rejects) once every face has loaded or failed; an export waits for it
let facesReady: Promise<void> = Promise.resolve();

type Post = (m: RenderMessage, transfer?: Transferable[]) => void;
const post: Post = (m, transfer) =>
  (self as unknown as { postMessage: Post }).postMessage(m, transfer ?? []);

// How long the camera stands still before layers that draw more of a settled view are told so.
const SETTLE_MS = 150;
let cameraKey = '';
let settled = false;
let settleTimer: ReturnType<typeof setTimeout> | undefined;

/**
 * Tracks whether the view has settled: the camera, the canvas and whether any layer cares form a
 * key, and a change of it clears `settled` and starts the timer. When the timer fires the frame
 * is drawn again with `settled` set (from layer 0: a layer's pixels changed, its key did not).
 * Edits at a standing camera keep it settled.
 */
function noteView(frame: SceneFrame) {
  const wants = frame.layers.some((l) => l.visible && getLayerType(l.type)?.adapter?.settles);
  const { x, y, zoom } = frame.camera;
  const key = `${wants}|${x}|${y}|${zoom}|${frame.size.w}|${frame.size.h}|${frame.pixelRatio}`;
  if (key === cameraKey) return;
  cameraKey = key;
  settled = false;
  clearTimeout(settleTimer);
  if (!wants) return;
  settleTimer = setTimeout(() => {
    settled = true;
    backend?.resourcesChanged();
    redraw();
  }, SETTLE_MS);
}

/** Draw the last frame again, as soon as the queue allows. */
function redraw() {
  if (!lastFrame) return;
  pending = pending ?? lastFrame;
  if (!scheduled) {
    scheduled = true;
    setTimeout(drawPending, 0);
  }
}

/**
 * The faces into this worker's `fonts` (epic 23). Text measured before they arrive is measured
 * in the fallback, so when they land the frame is drawn again from layer 0.
 * The report goes back to the page once, as the probe for whether WKWebView's worker has
 * `fonts` at all.
 */
function startFaces() {
  facesReady = loadFaces(self as unknown as Parameters<typeof loadFaces>[0])
    .then((report) => {
      post({ type: 'faces', ...report });
      if (report.loaded.length > 0) {
        backend?.resourcesChanged();
        redraw();
      }
    })
    .catch((e) => {
      post({ type: 'faces', available: false, loaded: [], failed: [String(e)] });
    });
}

/**
 * The hatch kernel, before the page may send frames (it queues them until `inited`). Fetched
 * and compiled by hand: the MIME type under the Tauri protocol is unverified, so no streaming
 * compile. A kernel that fails to load leaves hatch layers drawing nothing; the rest still draws.
 */
async function loadKernel() {
  try {
    const res = await fetch(hatchWasmUrl);
    if (!res.ok) throw new Error(`${res.status} for ${hatchWasmUrl}`);
    setHatchKernel(await loadHatchKernel(await res.arrayBuffer()));
  } catch (e) {
    console.error('[render] the hatch kernel did not load; hatch layers draw nothing', e);
  }
}

async function handleInit(msg: Extract<RenderMessage, { type: 'init' }>) {
  registerBuiltinLayers();
  backend = new Canvas2DBackend();
  canvasRef = msg.canvas;

  // Ensure the OffscreenCanvas starts with clean, minimal dimensions
  if (canvasRef) {
    canvasRef.width = 1;
    canvasRef.height = 1;
  }

  backend.init(msg.canvas);
  backend.requestRedraw = () => {
    backend?.resourcesChanged();
    redraw();
  };
  await loadKernel();
  // Acknowledge initialization to the main thread
  post({ type: 'inited' });
  startFaces();
}

// Setting a canvas's width or height clears it, so the message only records the size and
// `drawPending` applies it, in the task that draws the picture: nothing empty is presented.
function handleResize(msg: Extract<RenderMessage, { type: 'resize' }>) {
  buffer = msg.buffer;
}

// Build with VITE_RENDER_PARITY=1: every frame is also drawn with no cache, on a canvas of its
// own, and compared byte for byte with the cached one.
const PARITY = import.meta.env.VITE_RENDER_PARITY === '1';
let reference: Canvas2DBackend | null = null;
let referenceCanvas: OffscreenCanvas | null = null;

function checkParity(frame: SceneFrame) {
  if (!canvasRef) return;
  const w = canvasRef.width;
  const h = canvasRef.height;
  if (!reference || !referenceCanvas) {
    referenceCanvas = new OffscreenCanvas(w, h);
    reference = new Canvas2DBackend();
    reference.useCache = false;
    reference.init(referenceCanvas);
  }
  if (referenceCanvas.width !== w || referenceCanvas.height !== h) {
    referenceCanvas.width = w;
    referenceCanvas.height = h;
  }
  reference.render(frame);
  const a = canvasRef.getContext('2d')?.getImageData(0, 0, w, h).data;
  const b = referenceCanvas.getContext('2d')?.getImageData(0, 0, w, h).data;
  if (!a || !b) return;
  for (let i = 0; i < a.length; i++) {
    if (a[i] !== b[i]) {
      console.error('[render] prefix cache differs from a full render at byte', i);
      return;
    }
  }
}

function drawPending() {
  scheduled = false;
  const frame = pending;
  pending = null;
  if (!frame) return;
  // the only place the bitmap is resized (see `handleResize`)
  const dpr = frame.pixelRatio || 1;
  const view = frame.size;
  const target = bitmapSize({ w: Math.max(buffer.w, view.w), h: Math.max(buffer.h, view.h) }, dpr);
  if (canvasRef && (canvasRef.width !== target.w || canvasRef.height !== target.h)) {
    canvasRef.width = target.w;
    canvasRef.height = target.h;
  }
  noteView(frame);
  if (backend) backend.settled = settled;
  // before the render: a layer that asks for another draw reads the frame being drawn
  lastFrame = frame;
  backend?.render(frame);
  if (!announcedDrawn) {
    announcedDrawn = true;
    post({ type: 'drawn' });
  }
  if (PARITY) checkParity(frame);
}

function handleRender(msg: Extract<RenderMessage, { type: 'render' }>) {
  // Fold the delta into the mirror now, so none is lost; draw only the newest frame.
  pending = decoder.decode(msg.frame);
  if (!scheduled) {
    scheduled = true;
    setTimeout(drawPending, 0);
  }
}

function handleTexture(msg: Extract<RenderMessage, { type: 'texture' }>) {
  backend?.setTexture(msg.id, msg.bitmap);
  // draw again with what is already known; the layer's state did not change
  redraw();
}

function handleIcon(msg: Extract<RenderMessage, { type: 'icon' }>) {
  backend?.setIcon(msg.path, msg.bitmap);
  redraw();
}

async function handleExport(msg: Extract<RenderMessage, { type: 'export' }>) {
  try {
    // the export measures its text in the faces, never in a fallback that is about to change
    await facesReady;
    if (!backend) throw new Error('the renderer is not ready');
    const png = await renderExportPng(backend, msg);
    post({ type: 'exported', id: msg.id, png }, [png]);
  } catch (e) {
    post({ type: 'export-error', id: msg.id, message: e instanceof Error ? e.message : String(e) });
  }
}

function handleDestroy() {
  clearTimeout(settleTimer);
  cameraKey = '';
  settled = false;
  backend?.destroy();
  backend = null;
  canvasRef = null;
  lastFrame = null;
  pending = null;
  buffer = { w: 0, h: 0 };
}

self.onmessage = (ev: MessageEvent<RenderMessage>) => {
  const msg = ev.data;
  switch (msg.type) {
    case 'init':
      void handleInit(msg);
      break;
    case 'resize':
      handleResize(msg);
      break;
    case 'render':
      handleRender(msg);
      break;
    case 'texture-drop':
      backend?.dropTexture(msg.id);
      break;
    case 'texture':
      handleTexture(msg);
      break;
    case 'icon':
      handleIcon(msg);
      break;
    case 'icon-drop':
      backend?.dropIcon(msg.path);
      break;
    case 'export':
      void handleExport(msg);
      break;
    case 'destroy':
      handleDestroy();
      break;
  }
};
