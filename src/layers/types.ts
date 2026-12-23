export type LayerTypeId = string;

import type { MapPalette } from '@/palettes/types';

export interface RenderEnv {
  /** Absent when the setting marks no terrain: everything draws as ever. */
  ground?: GroundEnv;
  zoom: number;
  /** The display's; it sizes backing stores. No adapter scales a drawing by it. */
  pixelRatio: number;
  /**
   * Device px per paper px: pixel ratio × fit × zoom on screen, output over paper size in an
   * export. What a line one device pixel wide (a hairline) is divided by.
   */
  deviceScale: number;
  /** The bitmap the view needs, in device px; the canvas itself may be larger. */
  device?: { w: number; h: number };
  /** The paper in paper px (epic 07 story 6): what adapters draw in, from the projection. */
  size: { w: number; h: number; trim?: number };
  /** The states of the frame's visible title layers: the compass keeps clear of them. */
  titles?: readonly unknown[];
  /** Where the paper sits in the canvas, in CSS px; no adapter reads it. */
  paperRect: { x: number; y: number; w: number; h: number };
  camera: { x: number; y: number; zoom: number };
  /** The map's hex grid, the hexgrid layer's size and orientation: every map has one. */
  grid: { size: number; orientation: 'pointy' | 'flat' };
  palette: MapPalette;
  /** Decoded images by the path a layer refers to; the host loads them (epic 18). */
  textures?: ReadonlyMap<string, ImageBitmap>;
  /**
   * Places' icon masks by the path as written (epic 39); null for a file that can't be read, and
   * no entry while it is loading.
   */
  icons?: ReadonlyMap<string, ImageBitmap | null>;
  /**
   * The part of the paper on screen, in paper px (the camera's view clipped to the paper). The
   * host works it out; an adapter that draws more than the screen needs reads it here.
   */
  visible?: { x: number; y: number; w: number; h: number };
  /**
   * True once the camera has stood still for a moment (the host's, in the worker). An adapter
   * may then spend time on a sharper picture of what `visible` shows.
   */
  settled?: boolean;
  /** Asks the host to draw this frame again soon, after newer frames: work spread over frames. */
  requestRedraw?: () => void;
  /** Set by the export path: an adapter that keeps a cache for the screen must not use it. */
  exporting?: true;
}

/** Where the ground takes the setting's ink on dark (`render/ground.ts`). */
export interface GroundEnv {
  ink: string;
  /** Whether most of the ground in this box of paper px takes it. */
  isDark(x: number, y: number, w: number, h: number): boolean;
  /** Draws, then recolours to `ink` whatever of it lies over such ground. */
  tint(ctx: CanvasRenderingContext2D, draw: (ctx: CanvasRenderingContext2D) => void): void;
}

export interface LayerAdapter<State = unknown> {
  title: string;
  /** The adapter draws more once the view has settled (`RenderEnv.settled`): the host then redraws after a pause. */
  settles?: boolean;
  // Draw into main viewport canvas
  drawMain?: (ctx: CanvasRenderingContext2D, state: State, env: RenderEnv) => void;
  // A second drawing of the same layer, above the grid: the host draws it after the last layer
  // of the map's order (the grid) and before furniture, as its own scene layer with the same
  // state (`pass: 'over-grid'`). `drawMain` then draws only what belongs at the layer's own place.
  drawOverGrid?: (ctx: CanvasRenderingContext2D, state: State, env: RenderEnv) => void;
  // The two halves of a layer whose line a hatch stops at: its fills at its own place
  // (`pass: 'fills'`), its line above the hatch (`pass: 'line'`).
  drawFills?: (ctx: CanvasRenderingContext2D, state: State, env: RenderEnv) => void;
  drawLine?: (ctx: CanvasRenderingContext2D, state: State, env: RenderEnv) => void;
  // Optional scene/overview rendering
  drawSceneView?: (ctx: CanvasRenderingContext2D, state: State, env: RenderEnv) => void;
  // Optional hit testing for selection tools
  hitTest?: (pt: { x: number; y: number }, state: State, env: RenderEnv) => boolean;
  // Invalidation key — used by host to detect visual-impacting changes
  // Required: adapters must return a stable string that changes only when visuals change.
  getInvalidationKey: (state: State) => string;
}

export interface LayerPolicy {
  canDelete?: boolean; // default true
  canDuplicate?: boolean; // default true
  maxInstances?: number; // default unlimited
}

export interface LayerType<State = unknown> {
  id: LayerTypeId;
  title: string;
  adapter: LayerAdapter<State>;
  policy?: LayerPolicy;
}

export interface LayerInstance<State = unknown> {
  id: string;
  type: LayerTypeId;
  name?: string;
  visible: boolean;
  locked?: boolean;
  state: State;
}
