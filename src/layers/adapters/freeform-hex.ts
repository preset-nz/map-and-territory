import { hexPath, parseAxialKey } from '@/layers/hex-utils';
import type { LayerAdapter } from '@/layers/types';
import { fnv1a } from '@/lib/fnv';
import { corners, toPoint } from '@/lib/hex/layout';
import { resolveCellFill } from '@/palettes/terrain-fill';
import type { MapPalette } from '@/palettes/types';

type FreeformRenderMode = 'paint' | 'texture-fill';
type TextureTilingMode = 'stretch' | 'fit' | 'repeat';
type TextureOverlayMode = 'normal' | 'overlay' | 'screen' | 'multiply';

export interface FreeformCell {
  terrainId?: string;
  baseType?: string;
  color?: string; // explicit override
  /** A hatch layer's source gives a hex its own tone (shading from a noise layer). */
  tone?: number;
}

export interface FreeformState {
  cells: Record<string, FreeformCell>; // key: "q,r"
  opacity: number; // 0..1
  brushTerrainId?: string;
  brushColor?: string; // if set, overrides terrain color when painting new cells
  fillMode?: 'auto' | 'same-value' | 'empty-only';
  renderMode: FreeformRenderMode;
  /** A coast draws this layer's fill to its line (epic 36): no hexes are filled here. */
  coasted?: boolean;
  /** The image's path as written (epic 18); the bitmap arrives through `env.textures`. */
  texture?: string;
  textureFillInvert: boolean;
  textureOffsetX: number;
  textureOffsetY: number;
  textureScale: number;
  textureRotation: number; // degrees
  textureTiling: TextureTilingMode;
  textureOverlayMode: TextureOverlayMode;
}

interface PathSink {
  moveTo(x: number, y: number): void;
  lineTo(x: number, y: number): void;
  closePath(): void;
}

export function traceHexPath(
  target: PathSink,
  center: { x: number; y: number },
  layout: { size: number; orientation: 'pointy' | 'flat' },
) {
  const pts = corners(center, {
    size: layout.size,
    orientation: layout.orientation,
    origin: { x: 0, y: 0 },
  });
  if (!pts.length) return;
  target.moveTo(pts[0]!.x, pts[0]!.y);
  for (let i = 1; i < pts.length; i++) {
    target.lineTo(pts[i]!.x, pts[i]!.y);
  }
  target.closePath();
}

function colorForCell(palette: MapPalette | undefined, cell: FreeformCell): string {
  if (cell.color) return cell.color;
  return resolveCellFill(palette, cell);
}

/**
 * A key for painted cells: every cell's place, terrain, base type, colour and tone, in key order so equal content
 * gives one key. The host memoises a key per state object, so this runs once per edit.
 */
export function cellsKey(cells: Record<string, FreeformCell>): string {
  const entries = Object.entries(cells).sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0));
  const hash = fnv1a(
    entries.flatMap(([k, c]) =>
      c.tone === undefined
        ? [k, c.terrainId ?? '', c.baseType ?? '', c.color ?? '']
        : [k, c.terrainId ?? '', c.baseType ?? '', c.color ?? '', String(c.tone)],
    ),
  );
  return `${entries.length}:${hash}`;
}

export const FreeformAdapter: LayerAdapter<FreeformState> = {
  title: 'Freeform',
  drawMain(ctx, state, env) {
    const { size, orientation } = env.grid;
    const origin = { x: env.size.w / 2, y: env.size.h / 2 } as const;
    const layout = { size, orientation, origin } as const;

    if (state.renderMode === 'texture-fill') {
      const cells = Object.entries(state.cells);
      const invert = state.textureFillInvert;
      if (!state.texture) return;
      if (!invert && cells.length === 0) return;
      const bitmap = env.textures?.get(state.texture) ?? null;
      if (!bitmap) return;
      const width = env.size?.w ?? bitmap.width;
      const height = env.size?.h ?? bitmap.height;
      const offsetX = state.textureOffsetX;
      const offsetY = state.textureOffsetY;
      const scale = Math.max(0.05, Math.min(8, state.textureScale));
      const rotation = (state.textureRotation * Math.PI) / 180;
      const tiling = state.textureTiling;
      ctx.save();
      const overlayMode = state.textureOverlayMode;
      const compositeOperation = overlayMode === 'normal' ? 'source-over' : overlayMode;
      ctx.beginPath();
      if (invert) {
        ctx.rect(0, 0, width, height);
      }
      for (const [key] of cells) {
        const axial = parseAxialKey(key);
        const center = toPoint(axial, {
          size,
          origin,
          orientation,
        } as const);
        traceHexPath(ctx, center, layout);
      }
      if (invert) {
        ctx.clip('evenodd');
      } else {
        ctx.clip();
      }

      if (!invert && overlayMode !== 'normal') {
        for (const [key, cell] of cells) {
          ctx.beginPath();
          const axial = parseAxialKey(key);
          const center = toPoint(axial, {
            size,
            origin,
            orientation,
          } as const);
          traceHexPath(ctx, center, layout);
          ctx.fillStyle = colorForCell(env.palette, cell);
          ctx.fill();
        }
      }

      ctx.globalCompositeOperation =
        compositeOperation as CanvasRenderingContext2D['globalCompositeOperation'];
      ctx.save();
      ctx.translate(width / 2, height / 2);
      ctx.rotate(rotation);
      ctx.scale(scale, scale);
      ctx.translate(offsetX, offsetY);

      if (tiling === 'repeat') {
        const pattern = ctx.createPattern(bitmap as CanvasImageSource, 'repeat');
        if (pattern) {
          ctx.fillStyle = pattern;
          const span = Math.max(width, height) * 2;
          ctx.fillRect(-span, -span, span * 2, span * 2);
        } else {
          ctx.drawImage(bitmap, -width / 2, -height / 2, width, height);
        }
      } else {
        let drawW = width;
        let drawH = height;
        if (tiling === 'fit') {
          const ratio = Math.min(width / bitmap.width, height / bitmap.height);
          drawW = bitmap.width * ratio;
          drawH = bitmap.height * ratio;
        }
        ctx.drawImage(bitmap, -drawW / 2, -drawH / 2, drawW, drawH);
      }

      ctx.restore();
      ctx.restore();
      return;
    }

    if (state.coasted) return;
    ctx.save();
    for (const [key, cell] of Object.entries(state.cells)) {
      const axial = parseAxialKey(key);
      // Convert axial to pixel center using shared helper (matches grid)
      const center = toPoint(axial, { size, origin, orientation } as const);
      hexPath(ctx, center, layout);
      ctx.fillStyle = colorForCell(env.palette, cell);
      ctx.fill();
    }
    ctx.restore();
  },
  getInvalidationKey(state) {
    const cells = cellsKey(state.cells);
    const mode = state.renderMode;
    const textureId = state.texture ?? '-';
    const invert = state.textureFillInvert ? 1 : 0;
    const offsetX = state.textureOffsetX.toFixed(2);
    const offsetY = state.textureOffsetY.toFixed(2);
    const scale = state.textureScale.toFixed(3);
    const rotation = state.textureRotation.toFixed(2);
    const tiling = state.textureTiling;
    const overlay = state.textureOverlayMode;
    return `freeform:${cells}:${state.opacity}:${mode}:${overlay}:${textureId}:${invert}:${offsetX}:${offsetY}:${scale}:${rotation}:${tiling}:${state.coasted ? 1 : 0}`;
  },
};

export const FreeformType = {
  id: 'freeform',
  title: 'Freeform',
  adapter: FreeformAdapter,
  policy: { canDelete: true, canDuplicate: true },
} as const;
