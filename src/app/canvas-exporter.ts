// The export's way to the mounted canvas. It draws the active map at Fit: the same frame without
// the camera or the tool preview, on the map's paper size, whatever the window (epic 07 stories
// 3 and 6). Any map of the campaign can be drawn the same way, for the campaign's PDF (epic 32).
import type { useMirror } from '@preset.nz/pom';
import type { RenderSurface } from './canvas-surface';
import { exportFrame, type MapExporter, mapExporter, setMapExporter } from './export/render';
import { activeMapId, selection } from './selection';

/** Registers the surface as the exporter; returns the clean-up. */
export function registerExporter(
  surface: RenderSurface,
  mirror: ReturnType<typeof useMirror>,
): () => void {
  const exporter: MapExporter = {
    target: surface.service,
    current() {
      const mapId = activeMapId(selection.get(), mirror);
      return mapId ? exporter.of(mapId) : null;
    },
    of(mapId) {
      const frame = surface.printFrame(mapId);
      return frame ? { mapId, ...exportFrame(frame) } : null;
    },
    prepare: (frame) => surface.texturesReady(frame),
  };
  setMapExporter(exporter);
  return () => {
    // a newer canvas may have registered its own since
    if (mapExporter() === exporter) setMapExporter(null);
  };
}
