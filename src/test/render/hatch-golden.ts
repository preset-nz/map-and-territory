// Golden images for the hatch raster: committed zlib-compressed RGBA, regenerated with
// UPDATE_GOLDEN=1, compared with a per-channel tolerance. On a failure a PNG of what was drawn
// and of the golden goes to target/ (a plain node:zlib encoder: no PNG library, and jsdom's
// canvas is mocked, which is why the raster is canvas-free).
import fs from 'node:fs';
import path from 'node:path';
import zlib from 'node:zlib';

const DIR = path.resolve(__dirname, 'golden');

const CRC = (() => {
  const table = new Uint32Array(256);
  for (let n = 0; n < 256; n++) {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    table[n] = c >>> 0;
  }
  return table;
})();

function crc32(buf: Buffer): number {
  let c = 0xffffffff;
  for (const b of buf) c = CRC[(c ^ b) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

function chunk(type: string, data: Buffer): Buffer {
  const out = Buffer.alloc(12 + data.length);
  out.writeUInt32BE(data.length, 0);
  out.write(type, 4, 'ascii');
  data.copy(out, 8);
  out.writeUInt32BE(crc32(out.subarray(4, 8 + data.length)), 8 + data.length);
  return out;
}

/** An 8-bit RGBA PNG. */
export function encodePng(rgba: Uint8Array | Uint8ClampedArray, w: number, h: number): Buffer {
  const head = Buffer.alloc(13);
  head.writeUInt32BE(w, 0);
  head.writeUInt32BE(h, 4);
  head[8] = 8;
  head[9] = 6;
  const raw = Buffer.alloc((w * 4 + 1) * h);
  for (let y = 0; y < h; y++) {
    raw[y * (w * 4 + 1)] = 0;
    Buffer.from(rgba.buffer, rgba.byteOffset + y * w * 4, w * 4).copy(raw, y * (w * 4 + 1) + 1);
  }
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk('IHDR', head),
    chunk('IDAT', zlib.deflateSync(raw)),
    chunk('IEND', Buffer.alloc(0)),
  ]);
}

/** Holds `rgba` (w x h) to the committed golden `name`, within `tolerance` per channel. */
export function expectGolden(
  name: string,
  rgba: Uint8Array | Uint8ClampedArray,
  w: number,
  h: number,
  tolerance = 1,
) {
  const file = path.join(DIR, `${name}.rgba.z`);
  if (process.env.UPDATE_GOLDEN === '1') {
    fs.mkdirSync(DIR, { recursive: true });
    fs.writeFileSync(
      file,
      zlib.deflateSync(Buffer.from(rgba.buffer, rgba.byteOffset, rgba.byteLength)),
    );
    return;
  }
  if (!fs.existsSync(file)) throw new Error(`no golden ${name}: run with UPDATE_GOLDEN=1`);
  const want = zlib.inflateSync(fs.readFileSync(file));
  let worst = 0;
  let bad = 0;
  if (want.length !== rgba.length) bad = -1;
  else {
    for (let i = 0; i < rgba.length; i++) {
      const d = Math.abs(rgba[i] - want[i]);
      if (d > tolerance) bad++;
      worst = Math.max(worst, d);
    }
  }
  if (bad !== 0) {
    const out = path.resolve(__dirname, '../../../target/hatch-golden');
    fs.mkdirSync(out, { recursive: true });
    fs.writeFileSync(path.join(out, `${name}.got.png`), encodePng(rgba, w, h));
    if (want.length === rgba.length) {
      fs.writeFileSync(path.join(out, `${name}.want.png`), encodePng(want, w, h));
    }
    throw new Error(
      `${name} differs from its golden (${bad} bytes, worst ${worst}); PNGs in target/hatch-golden/`,
    );
  }
}
