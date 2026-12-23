Render Pipeline (Overview)

- A SceneFrame (size, pixel ratio, paper, camera, layers, palette, paper edge) is built from the document mirror by `src/app/scene/frame.ts`; `src/app/canvas-host.tsx` sends it on.
- `RenderService` (`service.ts`) posts resizes, delta-encoded frames (`delta.ts`), textures and exports to a worker (`worker.ts`), which draws on an OffscreenCanvas.
- The backend (`backends/canvas2d.ts`) orchestrates drawing and leaves the visuals to layer adapters.

Key points

- The backend draws the visible layers bottom to top with `getLayerType(layer.type).adapter.drawMain(ctx, state, env)`, `drawOverGrid` for an entry whose `pass` is `over-grid`, or `drawFills` and `drawLine` for a coast with a hatch over it (`fills`, `line`).
- Once per frame the backend works out:
  - the paper view (`paperView`, `geometry.ts`): the paper's screen rect and the fit that scales its size in paper px (from the projection, `print::paper_size` in Rust) into it.
  - the hex grid's size and orientation (`gridEnv`, `grid-env.ts`) for adapters that align to the grid.
- The Paper adapter draws the paper fill; the backend draws only a simple paper outline, in the colour the frame carries (`paperEdge`, resolved by `src/app/scene/paper-edge.ts`).
- The canvas element and its bitmap keep the screen's size and the wrapper clips them (`src/app/canvas-buffer.ts`, `canvas-surface.ts`): the window resizing never stretches or clears the picture. The worker sets the bitmap's size only in the task that draws.
- Shared by adapters: `faces.ts` (every canvas `font` string), `hand.ts` (drawing by hand), `furniture.ts` (anchors and insets), `measure.ts` (text widths).

Worker

- The worker is the only renderer. If it can't start, the service logs the stage it failed at and no map is drawn.
- Unit tests call the backend and adapters with mock contexts, without a worker.
