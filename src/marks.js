// Shapes drawn flat on the stones: Tether marks, and a bend's Perfect zone.
// The camera shader projects them, so a moving camera does not rebuild them.
//
// A Tether runs across three stones on a straight: a circle on the first
// stone, where the press begins, and a square on the last, where it ends,
// joined by a channel. All of it sits in a dark lane that spans the stones.
// The shader sends a pulse of light from the circle to the square, and turns
// the stretch the spark held across green.

/** Numbers per vertex: x z, color, line. */
export const PLANE_FLOATS = 10;

const TAU = Math.PI * 2;
const LANE = 0, LIT = 1;

const add = (a, b) => [a[0] + b[0], a[1] + b[1]];
const mul = (a, s) => [a[0] * s, a[1] * s];
const clear = c => [c[0], c[1], c[2], 0];

/** The mark over three stones. `hold` is the stretch held so far, as [from, to] in z. */
export function tether(slots, fade, hold) {
  if (fade < 0.05) return new Float32Array(0);
  const p0 = [slots[0].x, slots[0].z];
  const span = [slots[2].x - p0[0], slots[2].z - p0[1]];
  const len = Math.hypot(span[0], span[1]);
  const d = mul(span, 1 / len), n = [-d[1], d[0]];
  // A stone is a square turned to the track. This is half its side.
  const half = Math.min(...slots.map(s => s.r)) / Math.SQRT2;
  const circle = 0.34 * half, square = 0.30 * half;
  const start = -0.86 * half, end = len + 0.86 * half;
  const [from, to] = hold ?? [1, 0];
  const out = [];

  // The last four numbers of a vertex: how far along the Tether it is, 0 at
  // the circle to 1 past the square; the held stretch, empty when from > to;
  // and 0 for the lane, which does not glow, or 1 for lit strokes.
  const vert = (p, c, kind) => {
    const s = (p[0] - p0[0]) * d[0] + (p[1] - p0[1]) * d[1];
    out.push(p[0], p[1], c[0], c[1], c[2], c[3], (s - start) / (end - start), from, to, kind);
  };
  const quad = (corners, kind) => {
    for (const i of [0, 1, 2, 0, 2, 3]) vert(corners[i][0], corners[i][1], kind);
  };
  /** A straight stroke with soft edges, extended at the ends so corners close. */
  const band = (a, b, halfW, fringe, col, kind) => {
    const run = [b[0] - a[0], b[1] - a[1]];
    const dir = mul(run, 1 / Math.hypot(run[0], run[1])), nrm = [-dir[1], dir[0]];
    a = add(a, mul(dir, -halfW));
    b = add(b, mul(dir, halfW));
    const rows = [[halfW + fringe, clear(col)], [halfW, col], [-halfW, col], [-(halfW + fringe), clear(col)]];
    for (let k = 0; k < 3; k++) {
      const [o0, c0] = rows[k], [o1, c1] = rows[k + 1];
      quad([[add(a, mul(nrm, o0)), c0], [add(b, mul(nrm, o0)), c0], [add(b, mul(nrm, o1)), c1], [add(a, mul(nrm, o1)), c1]], kind);
    }
  };
  const ring = (c, radius, halfW, fringe, col) => {
    const rows = [[radius + halfW + fringe, clear(col)], [radius + halfW, col], [Math.max(0, radius - halfW), col], [Math.max(0, radius - halfW - fringe), clear(col)]];
    const steps = 32;
    for (let i = 0; i < steps; i++) {
      const a0 = TAU * i / steps, a1 = TAU * (i + 1) / steps;
      const u0 = [Math.cos(a0), Math.sin(a0)], u1 = [Math.cos(a1), Math.sin(a1)];
      for (let k = 0; k < 3; k++) {
        const [r0, c0] = rows[k], [r1, c1] = rows[k + 1];
        quad([[add(c, mul(u0, r0)), c0], [add(c, mul(u1, r0)), c0], [add(c, mul(u1, r1)), c1], [add(c, mul(u0, r1)), c1]], LIT);
      }
    }
  };

  const at = (s, t) => [p0[0] + d[0] * s + n[0] * t, p0[1] + d[1] * s + n[1] * t];
  band(at(start, 0), at(end, 0), 0.46 * half, 0.06 * half, [0.05, 0.03, 0.04, 0.62 * fade], LANE);
  const corners = [at(len - square, -square), at(len + square, -square), at(len + square, square), at(len - square, square)];
  const halo = [0.95, 0.30, 0.12, 0.26 * fade], core = [0.95, 0.30, 0.12, fade];
  for (const [w, f, col] of [[0.15 * half, 0.13 * half, halo], [0.05 * half, 0.025 * half, core]]) {
    ring(p0, circle, w, f, col);
    band(at(circle, 0), at(len - square, 0), w, f, col, LIT);
    for (let k = 0; k < 4; k++) band(corners[k], corners[(k + 1) % 4], w, f, col, LIT);
  }
  return new Float32Array(out);
}

/** A bend's Perfect zone: a soft filled disk with a bright ring at `radius`. It breathes with `pulse`. */
export function zone(x, z, radius, fade, pulse) {
  if (fade < 0.05) return new Float32Array(0);
  const out = [];
  const fill = [1, 0.86, 0.52, (0.16 + 0.10 * pulse) * fade];
  const edge = [1, 0.92, 0.70, (0.65 + 0.3 * pulse) * fade];
  const half = 0.022, soft = 0.02, steps = 48;
  const rows = [[radius - half - soft, clear(edge)], [radius - half, edge], [radius + half, edge], [radius + half + soft, clear(edge)]];
  const vert = (a, r, c) => out.push(x + Math.cos(a) * r, z + Math.sin(a) * r, c[0], c[1], c[2], c[3], 0, 0, 0, 0);
  for (let k = 0; k < steps; k++) {
    const a0 = TAU * k / steps, a1 = TAU * (k + 1) / steps;
    vert(a0, 0, fill);
    vert(a0, radius - half, fill);
    vert(a1, radius - half, fill);
    for (let w = 0; w < 3; w++) {
      const [r0, c0] = rows[w], [r1, c1] = rows[w + 1];
      vert(a0, r0, c0); vert(a1, r0, c0); vert(a1, r1, c1);
      vert(a0, r0, c0); vert(a1, r1, c1); vert(a0, r1, c1);
    }
  }
  return new Float32Array(out);
}
