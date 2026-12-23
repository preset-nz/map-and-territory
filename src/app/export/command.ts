// File ▸ Export ▸ Map as PNG… (epic 07 story 4) and Map as PDF… (story 5): choose a file, draw
// the active map, then write it as a PNG with the sheet's dpi stamped in, or place it in a PDF.
// Campaign as PDF… (epic 32 story 2) draws every map and writes them as one PDF; in a booklet
// the same item is Booklet as PDF… (story 6), the pages in order. Rust lays
// the pages out (epic 33 story 3); the flow here only draws and hands over.
// The steps are injected so the flow is tested without a window; `native.ts` supplies the real ones.
import { setPngDpi } from './png';
import type { ExportedMap } from './render';

export type ExportFormat = 'png' | 'pdf';

/** One map for the PDF: its PNG and its path, by which Rust lays out its page and key. */
export interface PdfSheet {
  png: Uint8Array;
  mapPath: string;
}

/**
 * Rust lays out each map's page with its key, builds the PDF and writes it. Returns the key
 * icons it couldn't use, by path as written: those places are printed with their numbers.
 */
export type WritePdf = (path: string, sheets: PdfSheet[]) => Promise<string[]>;

export interface ExportDeps {
  /** The suggested file name's stem: the map's name. */
  mapName: string | null;
  /** The map's path, so Rust can lay out its page and key in a PDF (epic 28). */
  mapPath: string | null;
  /** The campaign file's path, or null while Untitled. */
  documentPath: () => Promise<string | null>;
  /** The Save dialog: the chosen path, or null when cancelled. */
  chooseFile: (
    name: string,
    dir: string | undefined,
    format: ExportFormat,
  ) => Promise<string | null>;
  render: () => Promise<ExportedMap | null>;
  writeFile: (path: string, bytes: Uint8Array) => Promise<void>;
  writePdf: WritePdf;
  /** Status-bar message. */
  notify: (text: string, kind: 'info' | 'error') => void;
}

export type ExportResult = 'saved' | 'cancelled' | 'failed';

/** A file name from a map's name: no path separators or control characters, "Map" if empty. */
export function exportFileName(
  mapName: string | null | undefined,
  format: ExportFormat = 'png',
): string {
  // biome-ignore lint/suspicious/noControlCharactersInRegex: stripping them is the point
  const stem = (mapName ?? '').replace(/[/\\:\u0000-\u001f]/g, ' ').trim();
  return `${stem === '' ? 'Map' : stem}.${format}`;
}

/** The folder of a path, or undefined. */
function dirOf(path: string | null): string | undefined {
  if (!path) return undefined;
  const cut = Math.max(path.lastIndexOf('/'), path.lastIndexOf('\\'));
  return cut > 0 ? path.slice(0, cut) : undefined;
}

/** What to add to the notice when the key's icons `paths` couldn't be used. */
function unusedIcons(paths: string[]): string {
  if (paths.length === 0) return '';
  const names = paths.map((p) => p.slice(Math.max(p.lastIndexOf('/'), p.lastIndexOf('\\')) + 1));
  const what = names.length === 1 ? 'the icon' : 'the icons';
  return ` Could not use ${what} ${names.join(', ')}, so the key has no drawing there.`;
}

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

export async function exportMap(format: ExportFormat, deps: ExportDeps): Promise<ExportResult> {
  try {
    const dir = dirOf(await deps.documentPath());
    const path = await deps.chooseFile(exportFileName(deps.mapName, format), dir, format);
    if (path === null) return 'cancelled';
    const exported = await deps.render();
    if (!exported || (format === 'pdf' && deps.mapPath === null)) {
      deps.notify('Could not export: there is no map to draw.', 'error');
      return 'failed';
    }
    if (format === 'pdf' && deps.mapPath !== null) {
      // The PNG goes in as drawn: the PDF places its pixels, so there is no pHYs to stamp.
      const unused = await deps.writePdf(path, [
        { png: new Uint8Array(exported.png), mapPath: deps.mapPath },
      ]);
      const done = exported.clamped
        ? `Exported PDF. The map was larger than the export limit, so it is below ${exported.dpi} dpi.`
        : 'Exported PDF.';
      deps.notify(
        done + unusedIcons(unused),
        exported.clamped || unused.length > 0 ? 'error' : 'info',
      );
      return 'saved';
    }
    await deps.writeFile(path, setPngDpi(exported.png, exported.dpi));
    const { w, h } = exported.size;
    deps.notify(
      exported.clamped
        ? `Exported ${w} × ${h} px. The map was larger than the export limit, so it was drawn smaller than its size on the page.`
        : `Exported ${w} × ${h} px at ${exported.dpi} dpi.`,
      exported.clamped ? 'error' : 'info',
    );
    return 'saved';
  } catch (e) {
    deps.notify(`Could not export the map: ${message(e)}`, 'error');
    return 'failed';
  }
}

export interface CampaignExportDeps {
  /** The suggested file name's stem: the campaign's name. */
  campaignName: string | null;
  documentPath: () => Promise<string | null>;
  chooseFile: ExportDeps['chooseFile'];
  /** Every map in order, drawn on its page, with its path. */
  render: () => Promise<(ExportedMap & { mapPath: string })[]>;
  writePdf: WritePdf;
  notify: ExportDeps['notify'];
}

/** File ▸ Export ▸ Campaign as PDF…: every map, each with its layout, in one PDF. */
export async function exportCampaign(deps: CampaignExportDeps): Promise<ExportResult> {
  try {
    const dir = dirOf(await deps.documentPath());
    const name = exportFileName(deps.campaignName?.trim() || 'Campaign', 'pdf');
    const path = await deps.chooseFile(name, dir, 'pdf');
    if (path === null) return 'cancelled';
    const maps = await deps.render();
    if (maps.length === 0) {
      deps.notify('Could not export: the campaign has no map to draw.', 'error');
      return 'failed';
    }
    const unused = await deps.writePdf(
      path,
      maps.map(({ png, mapPath }) => ({ png: new Uint8Array(png), mapPath })),
    );
    const clamped = maps.find((m) => m.clamped);
    const count = maps.length === 1 ? '1 map' : `${maps.length} maps`;
    const done = clamped
      ? `Exported ${count} as PDF. A map was larger than the export limit, so it is below ${clamped.dpi} dpi.`
      : `Exported ${count} as PDF.`;
    deps.notify(done + unusedIcons(unused), clamped || unused.length > 0 ? 'error' : 'info');
    return 'saved';
  } catch (e) {
    deps.notify(`Could not export the campaign: ${message(e)}`, 'error');
    return 'failed';
  }
}

/** What Rust says of a booklet it wrote (src-tauri/src/export.rs). */
export interface BookletReport {
  pages: number;
  unusedIcons: string[];
  /** The names of the maps on no page. */
  unprinted: string[];
  /** Pages whose key didn't all fit. */
  shortKeys: { page: string; places: number; alone: boolean }[];
}

/** Rust puts the maps on their pages, builds the booklet's PDF and writes it. */
export type WriteBooklet = (path: string, sheets: PdfSheet[]) => Promise<BookletReport>;

export interface BookletExportDeps extends Omit<CampaignExportDeps, 'writePdf'> {
  writeBooklet: WriteBooklet;
}

/** How many left-out maps the notice names before it only counts them. */
const NAMED_MAPS = 3;

function counted(n: number, what: string): string {
  return n === 1 ? `1 ${what}` : `${n} ${what}s`;
}

/** What the booklet's PDF doesn't hold: maps on no page, and places that didn't fit. */
function leftOut({ unprinted, shortKeys }: BookletReport): string {
  let out = '';
  if (unprinted.length > 0) {
    const are = unprinted.length === 1 ? 'is on no page and isn’t' : 'are on no page and aren’t';
    const names = unprinted.length > NAMED_MAPS ? '' : `: ${unprinted.join(', ')}`;
    out += ` ${counted(unprinted.length, 'map')} ${are} printed${names}.`;
  }
  const cut = shortKeys.filter((k) => !k.alone);
  if (cut.length > 0) {
    const pages = cut.map((k) => `${k.page} (${counted(k.places, 'place')} left out)`);
    out += ` The key didn’t all fit on ${pages.join(', ')}.`;
  }
  const alone = shortKeys.filter((k) => k.alone);
  if (alone.length > 0) {
    const pages = alone.map((k) => k.page).join(', ');
    out += ` No key is printed for ${pages}: a map alone has no room for one.`;
  }
  return out;
}

/** File ▸ Export ▸ Booklet as PDF…: the pages in order, blank ones blank. */
export async function exportBooklet(deps: BookletExportDeps): Promise<ExportResult> {
  try {
    const dir = dirOf(await deps.documentPath());
    const name = exportFileName(deps.campaignName?.trim() || 'Booklet', 'pdf');
    const path = await deps.chooseFile(name, dir, 'pdf');
    if (path === null) return 'cancelled';
    const maps = await deps.render();
    const report = await deps.writeBooklet(
      path,
      maps.map(({ png, mapPath }) => ({ png: new Uint8Array(png), mapPath })),
    );
    const clamped = maps.find((m) => m.clamped);
    const done = `Exported ${counted(report.pages, 'page')} as PDF.`;
    const large = clamped
      ? ` A map was larger than the export limit, so it is below ${clamped.dpi} dpi.`
      : '';
    const rest = leftOut(report) + unusedIcons(report.unusedIcons);
    deps.notify(done + large + rest, large || rest ? 'error' : 'info');
    return 'saved';
  } catch (e) {
    deps.notify(`Could not export the booklet: ${message(e)}`, 'error');
    return 'failed';
  }
}
