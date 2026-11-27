// OKLab lightness shifts, for the hatch ink: a hex's colour moved lighter or darker by a
// fraction of OKLab L (Ottosson's matrices). Pure; the PoC's `shade()` is the reference.

export type Rgb = [number, number, number];

const srgbToLinear = (c: number) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
const linearToSrgb = (c: number) =>
  c <= 0.0031308 ? c * 12.92 : 1.055 * Math.max(0, c) ** (1 / 2.4) - 0.055;

/** A CSS `#rgb`, `#rrggbb` or `#rrggbbaa` colour as 0..255 channels; null for anything else. */
export function parseHex(css: string): Rgb | null {
  const m = /^#([0-9a-f]{3}|[0-9a-f]{6}|[0-9a-f]{8})$/i.exec(css.trim());
  if (!m) return null;
  let h = m[1];
  if (h.length === 3) h = [...h].map((c) => c + c).join('');
  return [
    Number.parseInt(h.slice(0, 2), 16),
    Number.parseInt(h.slice(2, 4), 16),
    Number.parseInt(h.slice(4, 6), 16),
  ];
}

/**
 * The colour with its OKLab lightness moved by `dL` (clamped to 0..1), as rounded 0..255
 * channels. A colour that doesn't parse comes back black, shifted: a bad fill never throws.
 */
/** A colour's OKLab lightness, 0..1. */
export function lightness(colour: string | Rgb): number {
  const rgb = typeof colour === 'string' ? (parseHex(colour) ?? [0, 0, 0]) : colour;
  const [r, g, b] = rgb.map((c) => srgbToLinear(c / 255));
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  return 0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s;
}

/** How near black or white an ink may land before it turns the other way. */
const INK_ROOM = 0.1;

/**
 * The lightness shift that gives a hex's ink: `shade` as asked, unless that would run the ink
 * within INK_ROOM of black (or white), where it can't be told from the hex, in which case the
 * same amount the other way. Darker ink on black hills turns lighter, so the marks still show.
 */
export function inkShift(colour: string | Rgb, shade: number): number {
  const L = lightness(colour);
  if (shade < 0 && L + shade < INK_ROOM) return -shade;
  if (shade > 0 && L + shade > 1 - INK_ROOM) return -shade;
  return shade;
}

export function shiftLightness(colour: string | Rgb, dL: number): Rgb {
  const rgb = typeof colour === 'string' ? (parseHex(colour) ?? [0, 0, 0]) : colour;
  const [r, g, b] = rgb.map((c) => srgbToLinear(c / 255));
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  const L = 0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s;
  const A = 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s;
  const B = 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s;
  const L2 = Math.min(1, Math.max(0, L + dL));
  const l2 = (L2 + 0.3963377774 * A + 0.2158037573 * B) ** 3;
  const m2 = (L2 - 0.1055613458 * A - 0.0638541728 * B) ** 3;
  const s2 = (L2 - 0.0894841775 * A - 1.291485548 * B) ** 3;
  const out = [
    4.0767416621 * l2 - 3.3077115913 * m2 + 0.2309699292 * s2,
    -1.2684380046 * l2 + 2.6097574011 * m2 - 0.3413193965 * s2,
    -0.0041960863 * l2 - 0.7034186147 * m2 + 1.707614701 * s2,
  ].map((c) => Math.min(255, Math.max(0, Math.round(linearToSrgb(c) * 255))));
  return out as Rgb;
}
