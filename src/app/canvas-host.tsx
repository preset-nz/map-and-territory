import { useMirror } from '@preset.nz/pom';
import { useEffect, useRef } from 'react';
import { registerExporter } from './canvas-exporter';
import { attachGestures, type OnPointer } from './canvas-gestures';
import { createRenderSurface } from './canvas-surface';
import { useBlankPage } from './selection';

export type { OnPointer, PointerKind } from './canvas-gestures';

/**
 * Mounts a canvas, hands it to the render worker, and draws the active map from the document
 * mirror whenever the mirror, the selection or the canvas size changes.
 */
export function CanvasHost({ onPointer }: { onPointer?: OnPointer }) {
  const mirror = useMirror();
  const wrapRef = useRef<HTMLDivElement>(null);
  const blank = useBlankPage();
  // the latest handler, so a new one doesn't remount the canvas
  const pointerRef = useRef(onPointer);
  pointerRef.current = onPointer;

  useEffect(() => {
    const wrap = wrapRef.current;
    if (!wrap) return;
    const surface = createRenderSurface(wrap, mirror);
    if (!surface) return;
    // registered before the first draw, listeners after it
    const unregister = registerExporter(surface, mirror);
    surface.start();
    const detach = attachGestures(wrap, surface.frame, () => pointerRef.current);

    return () => {
      detach();
      surface.stop();
      unregister();
      surface.destroy();
    };
  }, [mirror]);

  // Named for the demo script (`scripts/demo`), which finds the canvas by it, and for a screen reader.
  return (
    <div className="relative h-full w-full">
      <div
        ref={wrapRef}
        role="img"
        aria-label="Map canvas"
        className="relative h-full w-full overflow-hidden"
      />
      {blank && (
        <p className="pointer-events-none absolute inset-0 grid place-items-center text-muted-foreground text-sm">
          Intentionally left blank
        </p>
      )}
    </div>
  );
}
