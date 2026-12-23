// Which page Booklet mode shows: the selected page, or the page the selected map (or a layer
// or place of it) is on. With nothing of a page's selected (the campaign, say, while its paper
// is changed) it stays on the page it was on, else the cover.
import { PAGES_PATH } from '../mirror';
import type { RowSource } from '../scene/frame';
import { activeMapId, type Selected } from '../selection';

export type Shown =
  | { kind: 'page'; id: string; map: string | null }
  /** The selected map is on no page, so nothing of it prints. */
  | { kind: 'unplaced'; map: string }
  | { kind: 'none' };

export function shownPage(selected: Selected, rows: RowSource, last: string | null): Shown {
  const pages = rows.nodeAt(PAGES_PATH)?.orders?.pages ?? [];
  const mapOn = (page: string) => {
    const map = rows.node(page)?.refs?.map?.node;
    return map && rows.node(map) ? map : null;
  };
  const page = (id: string): Shown => ({ kind: 'page', id, map: mapOn(id) });
  if (selected.kind === 'page' && pages.includes(selected.id)) return page(selected.id);
  if ((selected.kind === 'map' || selected.kind === 'layer') && rows.node(selected.id)) {
    const map = activeMapId(selected, rows);
    if (map) {
      const on = pages.find((p) => mapOn(p) === map);
      return on ? page(on) : { kind: 'unplaced', map };
    }
  }
  const stay = last && pages.includes(last) ? last : pages[0];
  return stay ? page(stay) : { kind: 'none' };
}
