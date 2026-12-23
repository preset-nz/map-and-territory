export interface PaperRect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface ComputePaperRectInput {
  canvasSize: { w: number; h: number };
  paper: { size: { w: number; h: number } };
  padding?: { x?: number; y?: number };
}

const MIN_PADDING_X = 12;
const MIN_PADDING_Y = 12;
const HORIZONTAL_PADDING_RATIO = 0.05; // mirror historical behavior (5% of canvas width)

/**
 * Computes the drawable paper rectangle, preserving aspect ratio with consistent padding.
 * Defaults align with legacy CanvasViewport/paper plugin logic to avoid visual churn.
 */
export function computePaperRect({ canvasSize, paper, padding }: ComputePaperRectInput): PaperRect {
  const canvasW = Math.max(0, canvasSize.w);
  const canvasH = Math.max(0, canvasSize.h);

  const basePaddingX = padding?.x ?? MIN_PADDING_X;
  const basePaddingY = padding?.y ?? MIN_PADDING_Y;

  const paddingX = Math.max(basePaddingX, canvasW * HORIZONTAL_PADDING_RATIO);
  const paddingY = basePaddingY;

  const availW = Math.max(0, canvasW - paddingX * 2);
  const availH = Math.max(0, canvasH - paddingY * 2);

  const { w: aw, h: ah } = paper.size;
  let paperW = availW;
  let paperH = availH > 0 ? (paperW * ah) / aw : 0;
  if (paperH > availH) {
    paperH = availH;
    paperW = availH > 0 ? (paperH * aw) / ah : 0;
  }

  const offsetX = paddingX + Math.max(0, (availW - paperW) / 2);
  const offsetY = paddingY;

  return { x: offsetX, y: offsetY, w: paperW, h: paperH };
}

export interface PaperView {
  /** Where the paper sits in the canvas, in CSS px. */
  rect: PaperRect;
  /** The paper in paper px. */
  size: { w: number; h: number };
  /** CSS px per paper px at zoom 1; 0 when the canvas has no room for the paper. */
  fit: number;
}

/**
 * The paper as a canvas shows it, `size` being the map's paper in paper px (the projection's): its screen rect and the one scale from paper px into it.
 * The backend, the camera's inputs, pointer-to-hex and the tools all go through this.
 */
export function paperView(
  canvasSize: { w: number; h: number },
  size: { w: number; h: number },
): PaperView {
  const rect = computePaperRect({ canvasSize, paper: { size } });
  const fit = rect.w > 0 && rect.h > 0 ? rect.w / size.w : 0;
  return { rect, size, fit };
}

/**
 * The part of the paper the canvas shows, in paper px: the camera's corner and the paper's size
 * over the zoom, clipped to the paper. Empty (zero size) when none of it is in view.
 */
export function visiblePaper(
  size: { w: number; h: number },
  camera: { x: number; y: number; zoom: number },
): PaperRect {
  const zoom = camera.zoom > 0 ? camera.zoom : 1;
  const x0 = Math.max(0, camera.x || 0);
  const y0 = Math.max(0, camera.y || 0);
  const x1 = Math.min(size.w, (camera.x || 0) + size.w / zoom);
  const y1 = Math.min(size.h, (camera.y || 0) + size.h / zoom);
  return x1 > x0 && y1 > y0 ? { x: x0, y: y0, w: x1 - x0, h: y1 - y0 } : { x: 0, y: 0, w: 0, h: 0 };
}

/** A point in canvas CSS px as paper px at zoom 1 from the paper's top-left: what the camera takes. */
export function viewToFitted(view: PaperView, x: number, y: number): { x: number; y: number } {
  const f = view.fit || 1;
  return { x: (x - view.rect.x) / f, y: (y - view.rect.y) / f };
}

export const PaperGeometry = {
  computePaperRect,
  paperView,
} as const;

/** A canvas bitmap for a CSS size, in device pixels: the renderer and the element agree on it. */
export function bitmapSize(size: { w: number; h: number }, pixelRatio: number) {
  const dpr = pixelRatio || 1;
  return {
    w: Math.max(1, Math.floor(size.w * dpr)),
    h: Math.max(1, Math.floor(size.h * dpr)),
  };
}
