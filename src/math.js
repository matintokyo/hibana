// The small sums that the rules, the screens and the pictures share.

export const clamp = (v, lo = 0, hi = 1) => Math.min(hi, Math.max(lo, v));
export const lerp = (a, b, t) => a + (b - a) * t;
/** 0 at `a`, 1 at `b`, and a straight climb between. */
export const ramp = (a, b, x) => clamp((x - a) / (b - a));
/** The same climb, easing in and out. */
export const smooth = (a, b, x) => { const t = ramp(a, b, x); return t * t * (3 - 2 * t); };
