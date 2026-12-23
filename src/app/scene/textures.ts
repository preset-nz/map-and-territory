// Loads the images freeform layers refer to (epic 18). The renderer never touches Tauri, and
// a worker could not anyway, so the main thread fetches the bytes, decodes them and hands the
// bitmap over. A reference is a path as written; Rust resolves a relative one against the
// campaign file and checks the file, so what arrives here has passed the limits.
import { invoke } from '@tauri-apps/api/core';
import type { SceneFrame } from '@/render/types';

export type TextureStatus = 'loading' | 'ready' | 'missing';

export interface TextureLoaderDeps {
  load(path: string): Promise<ArrayBuffer>;
  decode(bytes: ArrayBuffer): Promise<ImageBitmap>;
  send(path: string, bitmap: ImageBitmap): void;
  /** Lets a sent bitmap go from the worker. */
  drop(path: string): void;
}

export interface TextureLoader {
  /** Starts loading every texture the frame names that is not yet known. */
  want(frame: SceneFrame): void;
  /**
   * Loads what the frame names and settles once each has been handed over or failed: an
   * export of a map that isn't on screen waits for it (epic 32).
   */
  ready(frame: SceneFrame): Promise<void>;
  status(path: string): TextureStatus | undefined;
  /** Forget a path so the next `want` tries again (the file may have come back). */
  retry(path: string): void;
  /** Forget every path that failed to load. True when there were any, so the caller redraws. */
  retryMissing(): boolean;
}

/** The paths freeform, paper and image layers in a frame refer to. */
export function texturePaths(frame: SceneFrame): string[] {
  const out = new Set<string>();
  for (const l of frame.layers) {
    const state = l.state as { texture?: unknown; file?: unknown };
    const t =
      l.type === 'image'
        ? state.file
        : l.type === 'freeform' || l.type === 'paper'
          ? state.texture
          : undefined;
    if (typeof t === 'string' && t) out.add(t);
  }
  return [...out];
}

/** How many images stay in the worker once nothing on screen or in the export names them. */
const KEEP = 8;

export function createTextureLoader(deps: TextureLoaderDeps): TextureLoader {
  const known = new Map<string, TextureStatus>();
  const pending = new Map<string, Promise<void>>();
  // what the screen and the last export draw: never let go, however many there are
  let onScreen: string[] = [];
  let exporting: string[] = [];

  // Past `KEEP`, the images named longest ago go. Their paths are forgotten with them, so the
  // next frame that names one loads it again.
  const letGo = () => {
    const ready = [...known].filter(([, status]) => status === 'ready').map(([path]) => path);
    let over = ready.length - KEEP;
    for (const path of ready) {
      if (over <= 0) return;
      if (onScreen.includes(path) || exporting.includes(path)) continue;
      known.delete(path);
      deps.drop(path);
      over--;
    }
  };

  const load = (paths: string[]) => {
    for (const path of paths) {
      const status = known.get(path);
      if (status) {
        // `known` runs from the path named longest ago to the latest
        known.delete(path);
        known.set(path, status);
        continue;
      }
      known.set(path, 'loading');
      const done = deps
        .load(path)
        .then((bytes) => deps.decode(bytes))
        .then((bitmap) => {
          if (known.get(path) !== 'loading') return;
          known.set(path, 'ready');
          deps.send(path, bitmap);
          letGo();
        })
        .catch((e) => {
          known.set(path, 'missing');
          console.warn('[textures] could not load', path, e);
        })
        .finally(() => pending.delete(path));
      pending.set(path, done);
    }
  };

  return {
    want(frame) {
      onScreen = texturePaths(frame);
      load(onScreen);
    },
    async ready(frame) {
      exporting = texturePaths(frame);
      load(exporting);
      await Promise.all(exporting.map((p) => pending.get(p)));
    },
    status: (path) => known.get(path),
    retry(path) {
      if (known.get(path) === 'missing') known.delete(path);
    },
    retryMissing() {
      let any = false;
      for (const [path, status] of known) {
        if (status !== 'missing') continue;
        known.delete(path);
        any = true;
      }
      return any;
    },
  };
}

/** The loader over Tauri: bytes from Rust, decoded in the webview. */
export function tauriTextureLoader(
  send: TextureLoaderDeps['send'],
  drop: TextureLoaderDeps['drop'],
): TextureLoader {
  return createTextureLoader({
    load: (file) => invoke<ArrayBuffer>('texture_bytes', { file }),
    decode: (bytes) => createImageBitmap(new Blob([bytes])),
    send,
    drop,
  });
}
