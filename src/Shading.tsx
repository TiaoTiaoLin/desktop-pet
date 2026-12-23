/**
 * The light and shade on Mochi's things, so they look round: everything is lit
 * from the top left, shaded in the ink's own plum along the bottom right.
 */
export const Shade = ({ d, o = 0.17 }: { d: string; o?: number }) => <path d={d} fill="#3b2f4a" fillOpacity={o} stroke="none" />;

export const Gloss = ({ d, w = 1.5, o = 0.8 }: { d: string; w?: number; o?: number }) => (
  <path d={d} fill="none" stroke="#fff" strokeOpacity={o} strokeWidth={w} strokeLinecap="round" />
);
