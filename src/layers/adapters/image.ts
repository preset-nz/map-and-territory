import { clampScale, drawFitted } from '@/layers/adapters/image-fit';
import type { LayerAdapter } from '@/layers/types';

export interface ImageState {
  /** The picture's path as written (epic 21); the bitmap arrives through `env.textures`. */
  file?: string;
  fit: 'cover' | 'contain' | 'repeat';
  scale: number;
  offsetX: number;
  offsetY: number;
  rotation: number;
  opacity: number;
  blend: string;
}

export const ImageAdapter: LayerAdapter<ImageState> = {
  title: 'Image',
  // Draws over the paper rect in paper space. Opacity and blend are the host's; a bitmap that is
  // missing or still loading draws nothing.
  drawMain(ctx, state, env) {
    const bitmap = state.file ? (env.textures?.get(state.file) ?? null) : null;
    if (!bitmap) return;
    const { w, h } = env.size;
    const ox = state.offsetX;
    const oy = state.offsetY;
    ctx.save();
    ctx.beginPath();
    ctx.rect(0, 0, w, h);
    ctx.clip();
    // offset in paper px, rotation about the middle of the paper
    ctx.translate(w / 2 + ox, h / 2 + oy);
    ctx.rotate((state.rotation * Math.PI) / 180);
    ctx.translate(-w / 2, -h / 2);
    drawFitted(
      ctx,
      bitmap,
      w,
      h,
      state.fit,
      clampScale(state.scale),
      Math.hypot(w, h) + Math.hypot(ox, oy),
    );
    ctx.restore();
  },
  getInvalidationKey(state) {
    return `image:${state.file ?? '-'}:${state.fit}:${state.scale}:${state.offsetX}:${state.offsetY}:${state.rotation}:${state.opacity}:${state.blend}`;
  },
};

export const ImageType = {
  id: 'image',
  title: 'Image',
  adapter: ImageAdapter,
  policy: { canDelete: true, canDuplicate: true },
} as const;
