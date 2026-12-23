// Prefix cache planning (epic 12 story 5). The backend keeps one bitmap: the composite of
// layers [0, p). A layer is unchanged when its id, pass, type, visibility and invalidation key
// are the same (README decision 3). Resources a layer draws from that arrive later (a texture,
// the faces) are counted in the frame's globals, so one landing redraws from layer 0. This
// module only decides; the backend owns the bitmap.
//
// Where the setting marks dark terrains, a layer that reads the ground also changes when a fill
// anywhere in the stack does (`ground.ts`), so no bitmap holding one outlives the ground it drew on.
import { gridEnv } from './grid-env';
import { readsGround } from './ground';
import { layerKey } from './keys';
import type { LayerPass, SceneFrame } from './types';

interface Entry {
  id: string;
  type: string;
  pass?: LayerPass;
  visible: boolean;
  key: string;
}

// The grid's size and orientation come from the hexgrid layer, the top one, but every layer
// below draws on them; so they belong to the whole frame, not to that one layer.
type Global = Pick<SceneFrame, 'size' | 'pixelRatio' | 'paper' | 'camera' | 'palette'> & {
  grid: ReturnType<typeof gridEnv>;
  /** Counts textures and faces that arrived; the backend's. */
  resources: number;
  /** The titles, which the compass below or above them in the stack draws round. */
  titles: string;
};

export interface PrefixPlan {
  /** Layers [0, reuse) come from the cached bitmap; 0 draws everything. */
  reuse: number;
  /** Snapshot the composite just before this layer index, or null. */
  snapshotAt: number | null;
}

const sameEntry = (a: Entry, b: Entry) =>
  a.id === b.id &&
  a.pass === b.pass &&
  a.type === b.type &&
  a.visible === b.visible &&
  a.key === b.key;

const sameGlobal = (a: Global, b: Global) =>
  a.size.w === b.size.w &&
  a.size.h === b.size.h &&
  a.pixelRatio === b.pixelRatio &&
  a.paper.size.w === b.paper.size.w &&
  a.paper.size.h === b.paper.size.h &&
  a.paper.color === b.paper.color &&
  a.camera.x === b.camera.x &&
  a.camera.y === b.camera.y &&
  a.camera.zoom === b.camera.zoom &&
  a.palette === b.palette &&
  a.resources === b.resources &&
  a.titles === b.titles &&
  a.grid?.size === b.grid?.size &&
  a.grid?.orientation === b.grid?.orientation;

const globalOf = (f: SceneFrame, resources: number): Global => ({
  size: { ...f.size },
  pixelRatio: f.pixelRatio,
  paper: { ...f.paper },
  camera: { ...f.camera },
  palette: f.palette,
  grid: gridEnv(f),
  resources,
  titles: f.layers
    .filter((l) => l.type === 'title' && l.visible)
    .map((l) => layerKey(l.type, l.state))
    .join('\n'),
});

type Snapshot = { p: number; global: Global; entries: Entry[]; ground: string };

export class PrefixPlanner {
  private prev: { global: Global; entries: Entry[]; ground: string } | null = null;
  private cache: Snapshot | null = null;
  private pending: Snapshot | null = null;

  /** `ground` is the frame's `groundKey`, empty where nothing is marked. */
  plan(frame: SceneFrame, resources = 0, ground = ''): PrefixPlan {
    const global = globalOf(frame, resources);
    const entries: Entry[] = frame.layers.map((l) => ({
      id: l.id,
      type: l.type,
      pass: l.pass,
      visible: l.visible,
      key: layerKey(l.type, l.state),
    }));
    const n = entries.length;

    // the lowest index that differs from the last frame; n when none does
    let i = n;
    if (!this.prev || !sameGlobal(this.prev.global, global)) i = 0;
    else {
      const was = this.prev.entries;
      i = Math.min(n, was.length);
      for (let k = 0; k < Math.min(n, was.length); k++) {
        if (!sameEntry(entries[k], was[k])) {
          i = k;
          break;
        }
      }
    }
    // the lowest layer that reads the ground; n when nothing is marked or none does
    const found = ground ? frame.layers.findIndex(readsGround) : -1;
    const reader = found < 0 ? n : found;
    if (this.prev && this.prev.ground !== ground) i = Math.min(i, reader);
    this.prev = { global, entries, ground };

    const c = this.cache;
    let reuse = 0;
    const stands = c && (c.ground === ground || c.p <= reader);
    if (c && stands && c.p > 0 && c.p <= n && sameGlobal(c.global, global)) {
      if (c.entries.every((e, k) => sameEntry(e, entries[k]))) reuse = c.p;
    }
    this.pending = null;
    if (reuse > 0 && i >= reuse) return { reuse, snapshotAt: null };
    const p = Math.min(i, n - 1);
    if (p < 1) {
      this.cache = null;
      return { reuse: 0, snapshotAt: null };
    }
    this.pending = { p, global, entries: entries.slice(0, p), ground };
    return { reuse, snapshotAt: p };
  }

  /** The backend took the snapshot the last plan asked for. */
  snapshotTaken() {
    if (this.pending) this.cache = this.pending;
    this.pending = null;
  }
}
