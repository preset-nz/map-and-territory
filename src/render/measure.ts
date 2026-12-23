// Measuring text for layout, in the font and letter spacing it will be drawn with.

/** What measuring needs of a context. */
export type Measure = Pick<CanvasRenderingContext2D, 'font' | 'measureText'>;

/** Sets letter spacing where the canvas has it; measuring and drawing then agree. */
export function track(ctx: object, px: number) {
  if ('letterSpacing' in ctx) (ctx as { letterSpacing: string }).letterSpacing = `${px}px`;
}

/**
 * The width of `text` in `font` and `tracking`, which stay set on the context. Left out, the
 * context's own are measured.
 */
export function textWidth(ctx: Measure, text: string, font?: string, tracking?: number): number {
  if (font !== undefined) ctx.font = font;
  if (tracking !== undefined) track(ctx, tracking);
  return ctx.measureText(text).width;
}
