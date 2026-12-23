// Where furniture sits (title, compass): at one of six anchors, `inset` in from the paper's
// edges. The inset's default is the kind's, in Rust. On a paper with a trim (Long and Page) the
// inset is at least twice the trim, so nothing is cut or sits on the cut.

export type Anchor =
  | 'top-left'
  | 'top-centre'
  | 'top-right'
  | 'bottom-left'
  | 'bottom-centre'
  | 'bottom-right';

/**
 * The top-left corner of a `w` × `h` box at `anchor`, in paper px. A negative inset reads as 0;
 * a centred box ignores the inset sideways. `paper.trim` is Rust's (`print::paper_trim`).
 */
export function placeBox(
  anchor: Anchor,
  inset: number,
  { w, h }: { w: number; h: number },
  paper: { w: number; h: number; trim?: number },
): { x: number; y: number } {
  const i = Math.max(0, inset, 2 * (paper.trim ?? 0));
  const [v, hz] = anchor.split('-');
  const x = hz === 'left' ? i : hz === 'right' ? paper.w - i - w : (paper.w - w) / 2;
  const y = v === 'bottom' ? paper.h - i - h : i;
  return { x, y };
}
