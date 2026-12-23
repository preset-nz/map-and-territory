// The Export submenu's webview bindings. Rust declares the item and its chord
// (src-tauri/src/menu.rs); the webview enables it with an active map and runs the export.
import type { Binding } from '@preset.nz/app-kit/core';
import { useMirror } from '@preset.nz/pom';
import { useCallback, useMemo, useSyncExternalStore } from 'react';
import type { DocRows } from '../mirror';
import { notice } from '../notice';
import { CAMPAIGN_PATH, MAPS_PATH } from '../scene/frame';
import { displayName, isBooklet } from '../scene/tree';
import { useActiveMapId } from '../selection';
import { type ExportFormat, exportBooklet, exportCampaign, exportMap } from './command';
import {
  chooseExportFile,
  currentDocumentPath,
  exportSheet,
  writeExportBooklet,
  writeExportFile,
  writeExportPdf,
} from './native';
import { bookletMaps, exportActiveMap, exportCampaignMaps } from './render';

export const EXPORT_PNG = 'file.export-map-png';
export const EXPORT_PDF = 'file.export-pdf';
export const EXPORT_CAMPAIGN_PDF = 'file.export-campaign-pdf';

/** The bindings for the Export items: enabled only with an active map. */
export function exportBindings(
  mapId: string | null,
  run: (format: ExportFormat | 'campaign') => void,
  anyMap: boolean = mapId !== null,
  booklet = false,
): Record<string, Binding> {
  // no map is active on a booklet's blank page, where the campaign's maps still export
  const enabled = mapId !== null;
  return {
    [EXPORT_PNG]: { enabled, run: () => run('png') },
    [EXPORT_PDF]: { enabled, run: () => run('pdf') },
    // one item for the whole campaign: a booklet's pages, blank ones too, or a collection's maps
    [EXPORT_CAMPAIGN_PDF]: {
      enabled: booklet || anyMap,
      label: booklet ? 'Booklet as PDF…' : 'Campaign as PDF…',
      run: () => run('campaign'),
    },
  };
}

export function useExportBindings(): Record<string, Binding> {
  const mirror = useMirror();
  const mapId = useActiveMapId();
  const run = useCallback(
    (format: ExportFormat | 'campaign') => {
      const rows: DocRows = mirror;
      if (format === 'campaign') {
        const name = rows.nodeAt(CAMPAIGN_PATH)?.values?.name;
        const deps = {
          campaignName: typeof name === 'string' ? name : null,
          documentPath: currentDocumentPath,
          chooseFile: chooseExportFile,
          notify: notice.show,
        };
        const done = isBooklet(rows.nodeAt(CAMPAIGN_PATH))
          ? exportBooklet({
              ...deps,
              render: () => exportCampaignMaps(rows, exportSheet, bookletMaps(rows)),
              writeBooklet: writeExportBooklet,
            })
          : exportCampaign({
              ...deps,
              render: () => exportCampaignMaps(rows, exportSheet),
              writePdf: writeExportPdf,
            });
        done.catch((e) => console.error('[export]', e));
        return;
      }
      const row = mapId ? rows.node(mapId) : undefined;
      exportMap(format, {
        mapName: row ? displayName(row, mirror.schema) : null,
        mapPath: row?.path ?? null,
        documentPath: currentDocumentPath,
        chooseFile: chooseExportFile,
        render: () => exportActiveMap(rows, exportSheet),
        writeFile: writeExportFile,
        writePdf: writeExportPdf,
        notify: notice.show,
      }).catch((e) => console.error('[export]', e));
    },
    [mirror, mapId],
  );
  const anyMap = useSyncExternalStore(
    (f) => mirror.subscribe(f),
    () => (mirror.nodeAt(MAPS_PATH)?.orders?.maps?.length ?? 0) > 0,
  );
  const booklet = useSyncExternalStore(
    (f) => mirror.subscribe(f),
    () => isBooklet(mirror.nodeAt(CAMPAIGN_PATH)),
  );
  return useMemo(() => exportBindings(mapId, run, anyMap, booklet), [mapId, run, anyMap, booklet]);
}
