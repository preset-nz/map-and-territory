export type LayerTypeId = string;

export interface Camera {
  x: number;
  y: number;
  zoom: number;
}

export interface PaperSpec {
  /** The paper in paper px, from the projection (Rust's `print::paper_size`), with its trim on
   * the shapes made to be trimmed (`print::paper_trim`). */
  size: { w: number; h: number; trim?: number };
  color: string;
}

/** The other ink and the terrains it goes over; absent when the setting marks none. */
export interface Ground {
  ink: string;
  marked: string[];
}

/** A part of a layer its kind draws on its own: what goes above the grid (`drawOverGrid`), or a
 * coast's fills (`drawFills`) with its line above the marks hatched between them (`drawLine`). */
export type LayerPass = 'over-grid' | 'fills' | 'line';

export interface SceneLayer<State = unknown> {
  id: string;
  type: LayerTypeId;
  visible: boolean;
  state: State;
  /** Unset for the layer's own place in the stack; one layer has at most one entry per pass. */
  pass?: LayerPass;
}

import type { MapPalette } from '@/palettes/types';
import type { FacesReport } from '@/render/faces';

export interface SceneFrame {
  size: { w: number; h: number };
  pixelRatio: number;
  paper: PaperSpec;
  camera: Camera;
  layers: SceneLayer[];
  palette: MapPalette;
  /** The paper edge's CSS colour, from the app's design token; none is drawn without it. */
  paperEdge?: string;
  ground?: Ground;
}

/** A layer on the wire: `state` is present only when it differs from the last one posted. */
export interface WireLayer {
  id: string;
  type: string;
  visible: boolean;
  state?: unknown;
  pass?: LayerPass;
}

/** `palette`: absent means unchanged. */
export interface WireFrame {
  size: { w: number; h: number };
  pixelRatio: number;
  paper: PaperSpec;
  camera: Camera;
  layers: WireLayer[];
  palette?: MapPalette;
  paperEdge?: string;
  ground?: Ground;
}

export interface RenderBackend {
  init(canvas: OffscreenCanvas): void;
  render(frame: SceneFrame): void;
  destroy(): void;
}

// Worker protocol
export type RenderMessage =
  | { type: 'init'; canvas: OffscreenCanvas; pixelRatio: number }
  | { type: 'inited' }
  /** Once: the worker has drawn its first frame onto the canvas. */
  | { type: 'drawn' }
  /** Once, after init: which faces the worker loaded (epic 23 story 1's WKWebView probe). */
  | ({ type: 'faces' } & FacesReport)
  /**
   * The canvas element's fixed CSS size, never smaller than the view: the bitmap covers it, so
   * it keeps its size while the window is resized. Applied with the next frame drawn.
   */
  | { type: 'resize'; buffer: { w: number; h: number } }
  | { type: 'render'; frame: WireFrame }
  | { type: 'texture'; id: string; bitmap: ImageBitmap }
  | { type: 'texture-drop'; id: string }
  /** A place's icon mask (epic 39); a null bitmap says its file can't be read. */
  | { type: 'icon'; path: string; bitmap: ImageBitmap | null }
  | { type: 'icon-drop'; path: string }
  | ExportMessage
  | { type: 'exported'; id: number; png: ArrayBuffer }
  | { type: 'export-error'; id: number; message: string }
  | { type: 'destroy' };

/**
 * The map at print size (epic 07 story 3). `frame` is whole, not a delta: it stays out of the
 * screen's delta stream. `logical` is paper space in CSS px, `out` the PNG's size in pixels.
 */
export interface ExportMessage {
  type: 'export';
  id: number;
  frame: SceneFrame;
  logical: { w: number; h: number };
  out: { w: number; h: number };
}
