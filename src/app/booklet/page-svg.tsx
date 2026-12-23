// A printed page as SVG, in the page's own points: the ground, the map's drawing, its rule,
// the key's lines as text and the icons. It draws what `booklet_page` says, where it says, the
// way `src-tauri/src/pdf.rs` writes it. The key is Helvetica, as in the PDF, with kerning and
// ligatures off, which the PDF's text has neither of.
import { useId } from 'react';
import type { Area, PagePreview } from './native';

const css = (c: readonly number[]) => `rgb(${c.map((v) => Math.round(v * 255)).join(' ')})`;

const KEY_STYLE: React.CSSProperties = {
  fontKerning: 'none',
  fontVariantLigatures: 'none',
  textRendering: 'geometricPrecision',
  whiteSpace: 'pre',
};

const box = (r: Area) => ({ x: r.x, y: r.y, width: r.w, height: r.h });

interface PageSvgProps {
  sheet: PagePreview;
  /** The map's drawing, once there is one. */
  map: string | null;
  /** The icons' masks as image URLs, in `sheet.masks` order. */
  masks: readonly string[];
  /** Screen pixels per point. */
  scale: number;
}

export function PageSvg({ sheet, map, masks, scale }: PageSvgProps) {
  // only what a `url(#…)` takes
  const id = useId().replace(/[^\w-]/g, '');
  const [w, h] = sheet.page;
  const { inks, mapRect, rule } = sheet;
  return (
    <svg
      role="img"
      aria-label={`${sheet.name || 'Page'}, page ${sheet.number} of ${sheet.of}`}
      viewBox={`0 0 ${w} ${h}`}
      width={w * scale}
      height={h * scale}
      className="shrink-0 shadow-lg"
    >
      <rect data-part="ground" width={w} height={h} fill={css(inks.ground)} />
      {sheet.map && (
        <>
          {/* the PDF puts the drawing on white, and its transparency with it */}
          <rect data-part="map-ground" {...box(mapRect)} fill="#fff" />
          {map && <image data-part="map" href={map} {...box(mapRect)} preserveAspectRatio="none" />}
        </>
      )}
      {rule > 0 && (
        <rect
          data-part="rule"
          x={mapRect.x + rule / 2}
          y={mapRect.y + rule / 2}
          width={Math.max(0, mapRect.w - rule)}
          height={Math.max(0, mapRect.h - rule)}
          fill="none"
          stroke="#000"
          strokeWidth={rule}
        />
      )}
      {sheet.lines.map((line) => (
        <text
          key={`${line.x} ${line.y}`}
          x={line.x}
          y={line.y}
          fontFamily="Helvetica"
          fontSize={line.size}
          fontWeight={line.bold ? 700 : 400}
          fill={css(line.grey ? inks.grey : inks.ink)}
          style={KEY_STYLE}
        >
          {line.text}
        </text>
      ))}
      {sheet.icons.map(({ icon, rect }, at) => {
        const mask = `icon-${id}-${at}`;
        return (
          <g key={mask}>
            <mask id={mask} maskUnits="userSpaceOnUse" {...box(rect)} style={{ maskType: 'alpha' }}>
              <image href={masks[icon]} {...box(rect)} preserveAspectRatio="none" />
            </mask>
            <rect data-part="icon" {...box(rect)} fill={css(inks.ink)} mask={`url(#${mask})`} />
          </g>
        );
      })}
    </svg>
  );
}
