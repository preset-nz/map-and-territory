// Booklet mode (epic 32 story 5): the shown page as it prints, over the canvas. The page's
// layout is asked of Rust after every change to the document; the map is drawn by the render
// worker as an export of it would be, at the size it has on screen. Nothing is asked or drawn
// while nothing changes.
import { useMirror } from '@preset.nz/pom';
import { useCallback, useEffect, useRef, useState, useSyncExternalStore } from 'react';
import { exportSize, mapExporter } from '../export/render';
import { useDocumentVersion } from '../mirror';
import { displayName } from '../scene/tree';
import { selection } from '../selection';
import { bookletPage, type PagePreview } from './native';
import { PageSvg } from './page-svg';
import { type Shown, shownPage } from './shown';

/** The space kept round the page, in CSS pixels. */
const PAD = 24;
/** And under it, for the line that says which page it is. */
const CAPTION = 28;

/** What `shownPage` says, kept as the selection or the document changes. */
function useShownPage(): Shown {
  const mirror = useMirror();
  const last = useRef<string | null>(null);
  const subscribe = useCallback(
    (f: () => void) => {
      const a = mirror.subscribe(f);
      const b = selection.subscribe(f);
      return () => {
        a();
        b();
      };
    },
    [mirror],
  );
  // a string, so a reading that says the same is the same
  const key = useSyncExternalStore(subscribe, () =>
    JSON.stringify(shownPage(selection.get(), mirror, last.current)),
  );
  const shown = JSON.parse(key) as Shown;
  if (shown.kind === 'page') last.current = shown.id;
  return shown;
}

/** An element's size, kept; 0 by 0 until it is measured. */
function useSize() {
  const [size, setSize] = useState({ w: 0, h: 0 });
  const ref = useCallback((el: HTMLDivElement | null) => {
    if (!el) return;
    const read = () => setSize({ w: el.clientWidth, h: el.clientHeight });
    const observer = new ResizeObserver(read);
    observer.observe(el);
    read();
    return () => observer.disconnect();
  }, []);
  return [ref, size] as const;
}

/** Moves when the window regains focus: a file put back is read again. */
function useFocusCount(): number {
  const [count, setCount] = useState(0);
  useEffect(() => {
    const bump = () => setCount((n) => n + 1);
    window.addEventListener('focus', bump);
    return () => window.removeEventListener('focus', bump);
  }, []);
  return count;
}

interface Wanted {
  page: string;
  mapId: string | null;
  box: { w: number; h: number };
}

interface Drawn {
  page: string;
  sheet: PagePreview;
  map: string | null;
  masks: string[];
}

/** Screen pixels per point: the whole page inside `box`. */
function scaleIn(sheet: PagePreview, box: { w: number; h: number }): number {
  const [w, h] = sheet.page;
  return Math.max(0, Math.min((box.w - 2 * PAD) / w, (box.h - 2 * PAD - CAPTION) / h));
}

const url = (bytes: BlobPart) => URL.createObjectURL(new Blob([bytes], { type: 'image/png' }));

async function draw({ page, mapId, box }: Wanted): Promise<Drawn | null> {
  const sheet = await bookletPage(page);
  if (!sheet) return null;
  let map: string | null = null;
  const exporter = mapExporter();
  const current = sheet.map && mapId ? (exporter?.of(mapId) ?? null) : null;
  if (exporter && current) {
    await exporter.prepare(current.frame);
    // as many pixels as it covers on screen, and never more than it prints
    const scale = scaleIn(sheet, box) * (window.devicePixelRatio || 1);
    const want = sheet.mapRect.w * scale;
    const f = Math.min(1, want / sheet.mapPx[0]);
    const { size } = exportSize({ w: sheet.mapPx[0] * f, h: sheet.mapPx[1] * f });
    map = url(await exporter.target.exportPng(current.frame, current.logical, size));
  }
  const masks = sheet.masks.map((m) => url(new Uint8Array(m)));
  return { page, sheet, map, masks };
}

const release = (d: Drawn | null) => {
  if (!d) return;
  for (const u of d.map ? [d.map, ...d.masks] : d.masks) URL.revokeObjectURL(u);
};

/**
 * The page drawn, redrawn when `wanted` or `changed` moves. One draw at a time: changes that
 * arrive during one are taken up together by the next, so a drag stays responsive.
 */
function useDrawnPage(wanted: Wanted | null, changed: string) {
  const [drawn, setDrawn] = useState<Drawn | null>(null);
  const [error, setError] = useState<string | null>(null);
  const next = useRef<Wanted | null>(null);
  const busy = useRef(false);
  const live = useRef(true);
  const shown = useRef<Drawn | null>(null);

  useEffect(() => {
    live.current = true;
    return () => {
      live.current = false;
      release(shown.current);
      shown.current = null;
    };
  }, []);

  const key = wanted ? JSON.stringify(wanted) : null;
  // biome-ignore lint/correctness/useExhaustiveDependencies: `key` stands for `wanted`, and `changed` asks for the same page again
  useEffect(() => {
    next.current = wanted;
    if (busy.current) return;
    busy.current = true;
    (async () => {
      while (live.current && next.current) {
        const want = next.current;
        next.current = null;
        try {
          const d = await draw(want);
          if (!live.current) return release(d);
          release(shown.current);
          shown.current = d;
          setDrawn(d);
          setError(null);
        } catch (e) {
          console.error('[booklet]', e);
          setError(e instanceof Error ? e.message : String(e));
        }
      }
      busy.current = false;
    })();
  }, [key, changed]);

  return { drawn, error };
}

function caption({ name, number, of, leftOut }: PagePreview): string {
  const side = number % 2 === 1 ? 'right-hand' : 'left-hand';
  const short =
    leftOut === 0 ? '' : ` · ${leftOut === 1 ? '1 place doesn’t' : `${leftOut} places don’t`} fit`;
  return `${name || 'Page'} · ${number} of ${of} · ${side}${short}`;
}

export function BookletView() {
  const mirror = useMirror();
  const shown = useShownPage();
  const [ref, box] = useSize();
  const version = useDocumentVersion();
  const focus = useFocusCount();
  const path = shown.kind === 'page' ? (mirror.node(shown.id)?.path ?? null) : null;
  const wanted: Wanted | null =
    shown.kind === 'page' && path && box.w > 0 && box.h > 0
      ? { page: path, mapId: shown.map, box }
      : null;
  const { drawn, error } = useDrawnPage(wanted, `${version} ${focus}`);

  let message: string | null = null;
  if (shown.kind === 'unplaced') {
    const row = mirror.node(shown.map);
    const name = row ? displayName(row, mirror.schema) : 'This map';
    message = `“${name}” is on no page, so it doesn’t print.`;
  } else if (shown.kind === 'none') message = 'This booklet has no pages.';
  else if (error) message = `The page can’t be shown: ${error}`;

  return (
    <div
      ref={ref}
      className="absolute inset-0 z-10 flex flex-col items-center justify-center gap-3 overflow-hidden bg-background"
    >
      {message ? (
        <p className="px-6 text-center text-muted-foreground text-sm">{message}</p>
      ) : (
        // never the page before it while this one is drawn
        drawn?.page === path && (
          <>
            <PageSvg
              sheet={drawn.sheet}
              map={drawn.map}
              masks={drawn.masks}
              scale={scaleIn(drawn.sheet, box)}
            />
            <p className="text-muted-foreground text-xs">{caption(drawn.sheet)}</p>
          </>
        )
      )}
    </div>
  );
}
