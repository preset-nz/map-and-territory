// The two modes of a booklet (epic 32 story 5): Map, for painting, and Booklet, the selected
// page as it prints. View state: never in the document, so switching touches neither it nor
// Undo. A collection has Map alone, and another document (New, Open) starts in Map.
import { type Binding, useTextFocus } from '@preset.nz/app-kit/core';
import { useMirror } from '@preset.nz/pom';
import { useCallback, useMemo, useSyncExternalStore } from 'react';
import { setMenuChecks } from '../booklet/native';
import { CAMPAIGN_PATH } from '../scene/frame';
import { isBooklet } from '../scene/tree';

export type ViewMode = 'map' | 'booklet';

export const MODE_MAP = 'view.mode-map';
export const MODE_BOOKLET = 'view.mode-booklet';

/** The mode chosen, and the document (the mirror's generation) it was chosen in. */
let chosen: { mode: ViewMode; generation: number } = { mode: 'map', generation: -1 };
const listeners = new Set<() => void>();

export const viewMode = {
  set(mode: ViewMode, generation: number) {
    chosen = { mode, generation };
    for (const f of listeners) f();
  },
  /** The mode shown: Booklet only where it was chosen, in a campaign that is a booklet. */
  get(booklet: boolean, generation: number): ViewMode {
    return booklet && chosen.generation === generation ? chosen.mode : 'map';
  },
  subscribe(f: () => void) {
    listeners.add(f);
    return () => {
      listeners.delete(f);
    };
  },
};

function useModeState(): { mode: ViewMode; booklet: boolean; generation: number } {
  const mirror = useMirror();
  const subscribe = useCallback(
    (f: () => void) => {
      const a = mirror.subscribe(f);
      const b = viewMode.subscribe(f);
      return () => {
        a();
        b();
      };
    },
    [mirror],
  );
  const booklet = useSyncExternalStore(subscribe, () => isBooklet(mirror.nodeAt(CAMPAIGN_PATH)));
  const generation = useSyncExternalStore(subscribe, () => mirror.generation);
  const mode = useSyncExternalStore(subscribe, () => viewMode.get(booklet, generation));
  return { mode, booklet, generation };
}

/** The mode shown. */
export const useViewMode = (): ViewMode => useModeState().mode;

/** View ▸ Map and Booklet: one ticked, and Booklet greyed in a collection. */
export function modeBindings(
  mode: ViewMode,
  booklet: boolean,
  choose: (mode: ViewMode) => void,
): Record<string, Binding> {
  return {
    [MODE_MAP]: { pressed: mode === 'map', run: () => choose('map') },
    [MODE_BOOKLET]: { enabled: booklet, pressed: mode === 'booklet', run: () => choose('booklet') },
  };
}

export function useModeBindings(): Record<string, Binding> {
  const { mode, booklet, generation } = useModeState();
  const typing = useTextFocus();
  const choose = useCallback(
    (next: ViewMode) => {
      viewMode.set(next, generation);
      // A check item flips itself when chosen. Choosing the ticked mode changes nothing here,
      // so nothing else would tick it again.
      const states = [
        { id: MODE_MAP, checked: next === 'map' },
        { id: MODE_BOOKLET, checked: next === 'booklet' },
      ];
      setMenuChecks(states, Boolean(typing));
    },
    [generation, typing],
  );
  return useMemo(() => modeBindings(mode, booklet, choose), [mode, booklet, choose]);
}
