// Booklet mode's two native calls: the page as it prints, from Rust (src-tauri/src/
// preview.rs), and the View menu's mode ticks. Every position here is the PDF's: the window
// draws them and lays nothing out.
import { invoke } from '@tauri-apps/api/core';

/** In points from the page's top-left. */
export interface Area {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** A line of the key: its left edge and baseline. */
export interface Line {
  x: number;
  y: number;
  size: number;
  bold: boolean;
  grey: boolean;
  text: string;
}

type Rgb = [number, number, number];

export interface PagePreview {
  name: string;
  /** From 1; odd is a right-hand page. */
  number: number;
  of: number;
  /** Width and height, in points. */
  page: [number, number];
  /** The map's path; null on a blank page. */
  map: string | null;
  mapRect: Area;
  /** The map's size in pixels as it prints. */
  mapPx: [number, number];
  dpi: number;
  /** The width of the rule inside the map's rectangle; 0 where none is printed. */
  rule: number;
  inks: { ground: Rgb; ink: Rgb; grey: Rgb };
  lines: Line[];
  icons: { icon: number; rect: Area }[];
  /** PNG bytes: black, the shape in the alpha. */
  masks: number[][];
  leftOut: number;
}

/** The page at `page` (its path), or null when there is none. */
export function bookletPage(page: string): Promise<PagePreview | null> {
  return invoke<PagePreview | null>('booklet_page', { page });
}

/** Sets the View menu's mode ticks, for when the menu has flipped one the window didn't. */
export function setMenuChecks(
  states: { id: string; checked: boolean }[],
  textFocus: boolean,
): void {
  invoke('app_kit_menu_state', { states, textFocus })?.catch(() => {});
}
