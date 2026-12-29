// The game's pictures, computed while it loads. Each is { w, h, data }, with
// four bytes a pixel: red, green, blue and alpha. Nothing here needs a browser.

const { abs, exp, sin, cos, sqrt, hypot, min, max, floor, round, PI } = Math;
const clamp = (v, lo = 0, hi = 1) => min(hi, max(lo, v));
const lerp = (a, b, t) => a + (b - a) * t;
/** 0 below `a`, 1 above `b`, and a straight or a smooth climb between. */
const ramp = (a, b, x) => clamp((x - a) / (b - a));
const smooth = (a, b, x) => { const t = ramp(a, b, x); return t * t * (3 - 2 * t); };
/** A bell curve: 1 at 0, and 1/e at `width`. */
const bell = (x, width) => exp(-((x / width) ** 2));

/** The stone's picture, four times the size of a stone of radius 1 before zoom. */
const TILE_W = 512, TILE_H = 320;

// -------------------------------------------------------------- tools

/** A picture from a function that writes a pixel's color, 0 to 1, into `out`. */
function shade(w, h, pixel) {
  const data = new Uint8ClampedArray(w * h * 4), out = [0, 0, 0, 0];
  for (let y = 0, i = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      out[0] = out[1] = out[2] = out[3] = 0;
      pixel(x, y, out);
      for (let c = 0; c < 4; c++) data[i++] = out[c] * 255;
    }
  }
  return { w, h, data };
}

/** Halves a picture's size, for smooth edges, weighing colors by their alpha. */
function halve({ w, h, data }) {
  const hw = w / 2, hh = h / 2, half = new Uint8ClampedArray(hw * hh * 4);
  for (let y = 0; y < hh; y++) {
    for (let x = 0; x < hw; x++) {
      const i = (y * w + x) * 8, sum = [0, 0, 0, 0];
      for (const j of [i, i + 4, i + w * 4, i + w * 4 + 4]) {
        const a = data[j + 3];
        for (let c = 0; c < 3; c++) sum[c] += data[j + c] * a;
        sum[3] += a;
      }
      const o = (y * hw + x) * 4;
      if (sum[3] > 0) for (let c = 0; c < 3; c++) half[o + c] = sum[c] / sum[3];
      half[o + 3] = sum[3] / 4;
    }
  }
  return { w: hw, h: hh, data: half };
}

/** Blurs a field of numbers. Past its edges, the field goes on as it ends. */
function blur(field, w, h, sigmaX, sigmaY = sigmaX) {
  const pass = (src, n, lines, step, stride, sigma) => {
    const reach = Math.ceil(sigma * 2.6), size = reach * 2 + 1;
    const weights = Float32Array.from({ length: size }, (_, k) => exp(-((k - reach) ** 2) / (2 * sigma * sigma)));
    const total = weights.reduce((a, b) => a + b);
    const line = new Float32Array(n + size), out = new Float32Array(src.length);
    for (let l = 0; l < lines; l++) {
      const base = l * stride;
      let any = false;
      for (let i = 0; i < n + size; i++) {
        line[i] = src[base + clamp(i - reach, 0, n - 1) * step];
        any ||= line[i] !== 0;
      }
      if (!any) continue;
      for (let i = 0; i < n; i++) {
        let sum = 0;
        for (let k = 0; k < size; k++) sum += line[i + k] * weights[k];
        out[base + i * step] = sum / total;
      }
    }
    return out;
  };
  return pass(pass(field, w, h, 1, w, sigmaX), h, w, w, 1, sigmaY);
}

/** Adds a round light to a pixel: strongest in the middle, gone at `radius`. */
function addLight(out, d, radius, [r, g, b, strength], power) {
  if (d >= radius) return;
  const a = strength * (1 - d / radius) ** power;
  out[0] = min(1, out[0] + r * a);
  out[1] = min(1, out[1] + g * a);
  out[2] = min(1, out[2] + b * a);
  out[3] += a * (1 - out[3]);
}

/** Lays a color over a pixel. */
function over(out, r, g, b, a) {
  const under = out[3] * (1 - a), sum = a + under;
  if (sum <= 0) return;
  out[0] = (r * a + out[0] * under) / sum;
  out[1] = (g * a + out[1] * under) / sum;
  out[2] = (b * a + out[2] * under) / sum;
  out[3] = sum;
}

/** Fills a flat, convex shape. It replaces what was there, even where it is see-through. */
function fill({ w, h, data }, points, color) {
  const ys = points.map(p => p[1]);
  for (let y = max(0, floor(min(...ys))); y < min(h, max(...ys)); y++) {
    // The row's middle crosses the outline twice, and the shape lies between.
    const mid = y + 0.5;
    let left = w, right = 0;
    points.forEach(([ax, ay], i) => {
      const [bx, by] = points[(i + 1) % points.length];
      if ((ay <= mid) === (by <= mid)) return;
      const x = ax + (bx - ax) * (mid - ay) / (by - ay);
      left = min(left, x);
      right = max(right, x);
    });
    for (let x = max(0, round(left)); x < min(w, round(right)); x++) data.set(color, (y * w + x) * 4);
  }
}

/** The four corners of a line `width` thick. */
function stroke([ax, ay], [bx, by], width) {
  const k = width / 2 / hypot(bx - ax, by - ay), nx = (ay - by) * k, ny = (bx - ax) * k;
  return [[ax + nx, ay + ny], [bx + nx, by + ny], [bx - nx, by - ny], [ax - nx, ay - ny]];
}

/** A random-looking number from 0 to 1 for a place on a grid, always the same one. */
function hash(x, y) {
  let n = Math.imul(x, 374761393) + Math.imul(y, 668265263) | 0;
  n = Math.imul(n ^ n >>> 13, 1274126177);
  return ((n ^ n >>> 16) & 0xffff) / 65535;
}

/** Random numbers from 0 to 1, the same every time. */
function random(seed) {
  return () => {
    seed = seed + 0x6D2B79F5 | 0;
    let t = Math.imul(seed ^ seed >>> 15, 1 | seed);
    t = t + Math.imul(t ^ t >>> 7, 61 | t) ^ t;
    return ((t ^ t >>> 14) >>> 0) / 2 ** 32;
  };
}

/** Layers of ever finer noise over a unit square, `cells` across at first. */
function layeredNoise(cells, seed, octaves, ridged = false) {
  const layers = [];
  let total = 0;
  for (let o = 0, amp = 1; o < octaves; o++, amp *= 0.55) {
    const n = cells * 2 ** o, side = n + 2, next = random(seed + o);
    layers.push({ n, side, amp, grid: Float32Array.from({ length: side * side }, next) });
    total += amp;
  }
  const ease = t => t * t * t * (t * (t * 6 - 15) + 10);
  return (x, y) => {
    let sum = 0;
    for (const { n, side, amp, grid } of layers) {
      const fx = clamp(x, 0, 0.999) * n, fy = clamp(y, 0, 0.999) * n, ix = fx | 0, iy = fy | 0;
      const tx = ease(fx - ix), ty = ease(fy - iy), i = iy * side + ix;
      const top = grid[i] + (grid[i + 1] - grid[i]) * tx;
      const bottom = grid[i + side] + (grid[i + side + 1] - grid[i + side]) * tx;
      let v = top + (bottom - top) * ty;
      if (ridged) v = (1 - abs(v * 2 - 1)) ** 2;
      sum += v * amp;
    }
    return sum / total;
  };
}

// -------------------------------------------------------------- the stone, and what lies on it

/** The colors of the stones and gates, from 0 to 255: in shade, in light, and at the edge. */
const PALETTES = {
  night: { lo: [14, 20, 38], hi: [92, 118, 168], edge: [240, 214, 156] },
  tide: { lo: [10, 28, 34], hi: [64, 140, 146], edge: [186, 244, 230] },
  storm: { lo: [22, 14, 40], hi: [122, 86, 168], edge: [230, 200, 255] },
  ember: { lo: [36, 14, 16], hi: [150, 64, 48], edge: [255, 186, 140] },
};
const SHINE = [255, 250, 236];

/** Runs over the stone's picture: u and v go from -1 to 1, and d = |u| + |v| is 1 at its edge. */
function onStone(pixel) {
  return shade(TILE_W, TILE_H, (x, y, out) => {
    const u = (x + 0.5) / TILE_W * 2 - 1, v = (y + 0.5) / TILE_H * 2 - 1, d = abs(u) + abs(v);
    if (d < 1.01) pixel(u, v, d, out, x, y);
  });
}

/** How lit the lacquer is, in red; the edge's color, in green; the moon's shine, in blue. */
function lacquerStone() {
  const aa = 2 / TILE_H * 1.35;
  return onStone((u, v, d, out, x, y) => {
    const top = clamp(0.5 - v * 0.5);
    let light = 0.05 + 0.95 * top ** 0.72;
    light *= 1 - 0.42 * smooth(0.15, 0.95, d);
    light *= 1 - 0.10 * abs(u);
    light *= 0.94 + 0.06 * hash(x >> 1, y >> 1); // grain, then brush marks
    light *= 0.985 + 0.015 * sin(u * 9 + hash(0, y) * 4);
    // The top facet catches the moon. The lower side is darker, so the stone has thickness.
    if (v < -0.02) light = min(1, light + 0.22 * smooth(-0.05, 0.62, -v) * (1 - smooth(0.55, 0.86, d)));
    light *= 1 - 0.28 * smooth(0.35, 1, v) * smooth(0.2, 0.8, d);
    out[0] = lerp(light, 0.015, smooth(0.905, 0.985, d));
    // Two thin lines of inlay, and gold dust that thins out toward the middle.
    const inlay = (bell(d - 0.66, 0.012) + 0.55 * bell(d - 0.615, 0.007)) * (0.35 + 0.45 * top);
    out[1] = edgeBand(d) * (0.42 + 0.58 * top ** 0.65) + inlay * 0.6 + goldDust(x, y) * smooth(0.18, 0.58, d) * (1 - smooth(0.58, 0.62, d));
    // The moon in the lacquer: a bright streak along the far corner, in a wide sheen.
    const bend = v + 0.45 - u * u * 0.9;
    const streak = bell(u, 0.30) * bell(bend, bend < 0 ? 0.10 : 0.055), sheen = bell(u - 0.04, 0.42) * bell(v + 0.40, 0.24);
    out[2] = (0.72 * streak + 0.28 * sheen) * (1 - smooth(0.60, 0.80, d));
    out[3] = 1 - smooth(1 - aa, 1 + aa, d);
  });
}

/** Specks of gold, one in some of the cells of a grid. */
function goldDust(x, y) {
  const cell = 9, cx = floor(x / cell), cy = floor(y / cell);
  if (hash(cx + 7, cy + 91) < 0.62) return 0;
  const px = (cx + 0.2 + 0.6 * hash(cx, cy)) * cell, py = (cy + 0.2 + 0.6 * hash(cx + 50, cy)) * cell;
  return bell(hypot(x - px, y - py), 0.7 + 0.8 * hash(cx, cy + 50)) * 0.75;
}

/** The bright band around a stone's edge. */
const edgeBand = d => smooth(0.74, 0.90, d) * (1 - smooth(0.945, 0.995, d));

/** Turns lacquer's light, edge and shine into a palette's colors. */
function lacquer({ w, h, data }, { lo, hi, edge }) {
  const out = new Uint8ClampedArray(data.length);
  for (let i = 0; i < data.length; i += 4) {
    if (data[i + 3] === 0) continue;
    const light = data[i] / 255, rim = data[i + 1] / 255, shine = data[i + 2] / 255;
    for (let c = 0; c < 3; c++) out[i + c] = lerp(lerp(lo[c], hi[c], light), edge[c], rim) + SHINE[c] * shine;
    out[i + 3] = data[i + 3];
  }
  return { w, h, data: out };
}

/** The edge band alone, in white, so the game can light it in any color. */
const stoneRim = () => onStone((u, v, d, out) => { out.fill(1, 0, 3); out[3] = edgeBand(d); });

/** A Tether stone's face: dark smoked glass with a fine grid that follows the stone's sides. */
const tetherFace = () => onStone((u, v, d, out) => {
  const line = t => bell(t - round(t), 0.035);
  const top = clamp(0.5 - v * 0.5), grid = max(line((u + v) * 7), line((u - v) * 7));
  const value = 0.06 + 0.06 * top + 0.10 * grid * (0.5 + 0.5 * top);
  out[0] = value * 0.86;
  out[1] = value * 0.95;
  out[2] = value * 1.12;
  out[3] = ramp(0, 0.03, 0.73 - d) * 0.92;
});

/**
 * A Rift: a plate of dark glass set inside a stone's edge, filled by a mine's
 * face, which is a light in a seam inside a ring of slanted stripes. `rock` is
 * the glass and its cuts. `glow` is the light alone, white, so the game can add
 * it in its own color.
 */
function rift() {
  const w = TILE_W * 2, h = TILE_H * 2;
  const stripesAt = (u, v, r) => ramp(0.335, 0.350, r) * ramp(0, 0.015, 0.5 - r) * ramp(0.2, 0.45, cos(Math.atan2(v, u) * 16 + (r - 0.42) * 30));
  const plate = new Float32Array(w * h), stripes = new Float32Array(w * h), height = new Float32Array(w * h);
  const seamAt = r => ramp(0.205, 0.220, r) * ramp(0, 0.015, 0.270 - r);
  const triggerAt = r => ramp(0, 0.02, 0.210 - r);
  for (let y = 0, i = 0; y < h; y++) {
    for (let x = 0; x < w; x++, i++) {
      const u = (x + 0.5) / w * 2 - 1, v = (y + 0.5) / h * 2 - 1, r = hypot(u, v);
      plate[i] = ramp(0, 0.035, 0.73 - abs(u) - abs(v));
      if (plate[i] === 0) continue;
      stripes[i] = stripesAt(u, v, r);
      // The stripes and the seam are cut in; the trigger is a raised cap.
      height[i] = plate[i] + triggerAt(r) * 0.8 - seamAt(r) * 0.6 - stripes[i] * 0.35;
    }
  }
  const haze = blur(stripes, w, h, 10, 6.25);
  const rock = shade(w, h, (x, y, out) => {
    const i = y * w + x;
    if (plate[i] === 0) return;
    const u = (x + 0.5) / w * 2 - 1, v = (y + 0.5) / h * 2 - 1, r = hypot(u, v);
    const lit = relief((height[i + 1] - height[i - 1]) * 40, (height[i + w] - height[i - w]) * 25, 0.2, 1.9);
    const seam = seamAt(r), trigger = triggerAt(r);
    const glass = 0.13 + 0.05 * (1 - r) + bell(u + v + 0.45, 0.30) * 0.10;
    const value = lerp(glass, 0, trigger) * lit + 0.26 * trigger * lit;
    const cut = value * (1 - 0.7 * seam) * (1 - 0.5 * stripes[i]);
    out[0] = cut * 0.94;
    out[1] = cut * 0.96;
    out[2] = cut * 1.04;
    out[3] = plate[i] * 0.97;
  });
  const glow = shade(w, h, (x, y, out) => {
    const i = y * w + x;
    if (plate[i] === 0) return;
    const u = (x + 0.5) / w * 2 - 1, v = (y + 0.5) / h * 2 - 1, r = hypot(u, v);
    out.fill(1, 0, 3);
    out[3] = min(1, (seamAt(r) + stripes[i] * 0.85 + haze[i] * 0.35 + bell(r, 0.09) + bell(r, 0.115) * 0.37 + bell(abs(u) + abs(v) - 0.685, 0.004) * 0.35) * plate[i]);
  });
  return { rock: halve(rock), glow: halve(glow) };
}

/** How lit a slope is from the upper left, 1 where it is flat. */
function relief(slopeX, slopeY, lo, hi) {
  return clamp((slopeX * 0.55 + slopeY * 0.62 + 0.56) / 0.56 / sqrt(slopeX * slopeX + slopeY * slopeY + 1), lo, hi);
}

// -------------------------------------------------------------- the gate

const ARCH_W = 880, ARCH_H = 720;
const ARCH = { x: 440, y: 392, rx: 252, ry: 236, foot: 456 };

/** A lacquer moon gate, in the same three lights as the stone, and the haze around it. */
function lacquerArch() {
  const w = ARCH_W, h = ARCH_H, n = w * h, { x: cx, y: cy, rx, ry, foot } = ARCH;
  const crown = cy - ry, span = foot - crown;
  // For each pixel, the nearest point on the gate's middle line: how far it
  // is, how high up the gate, which side the pixel is on, and how thick the
  // gate is there.
  const dist = new Float32Array(n).fill(1e6), along = new Float32Array(n), inward = new Float32Array(n), thick = new Float32Array(n).fill(1);
  const stamp = (px, py, half, high, ix, iy) => {
    const reach = half + 2.2;
    for (let y = floor(py - reach); y <= py + reach; y++) {
      for (let x = floor(px - reach); x <= px + reach; x++) {
        const dx = x + 0.5 - px, dy = y + 0.5 - py, d = sqrt(dx * dx + dy * dy), i = y * w + x;
        if (d >= dist[i]) continue;
        dist[i] = d;
        along[i] = clamp(high);
        thick[i] = half;
        inward[i] = dx * ix + dy * iy;
      }
    }
  };
  for (let k = 0; k <= 420; k++) {
    const t = PI * k / 420, px = cx + rx * cos(t), py = cy - ry * sin(t);
    const ix = cx - px, iy = cy - ry * 0.08 - py, len = hypot(ix, iy);
    stamp(px, py, 20 + 16 * max(0, sin(t)) ** 1.05, (foot - py) / span, ix / len, iy / len);
  }
  for (const side of [-1, 1]) {
    const spring = cx + side * rx, end = spring + side * 4;
    for (let k = 0; k <= 40; k++) {
      const py = lerp(cy, foot - 10, k / 40);
      stamp(lerp(spring, end, k / 40), py, 18, (foot - py) / span, -side, 0);
    }
    // A short flat shoe, so the post stands on the stone instead of ending in a ball.
    for (let k = 0; k <= 16; k++) stamp(end + (k / 16 - 0.5) * 40, foot - 6, 10, 0.04, 0, -1);
  }

  const cover = new Float32Array(n);
  const lights = shade(w, h, (x, y, out) => {
    const i = y * w + x, d = dist[i], half = thick[i];
    if (d > 1e5) return;
    const high = along[i], edge = d / half, s = clamp(inward[i] / half, -1.25, 1.25);
    cover[i] = 1 - smooth(half - 1.35, half + 1.35, d);
    let light = 0.34 + 0.42 * high ** 0.55;
    light *= 1 - 0.18 * smooth(0.1, 0.95, s);
    light *= 1 - 0.55 * smooth(0.86, 1, edge);
    light *= 0.985 + 0.015 * sin(x * 0.21 + sin(y * 0.07));
    // One moon on the crown.
    const facet = bell(x + 0.5 - cx - s * 30, 74) * bell(s + 0.42, 0.34) * cover[i];
    out[0] = light + 0.35 * facet;
    // The outer lip's band, and a thin line along the middle.
    const band = smooth(0.28, 0.62, edge) * (1 - smooth(0.90, 1.04, edge)) * (s < 0.15 ? 1 : 0.28) * (0.55 + 0.6 * high ** 0.4);
    const bow = ramp((foot - cy) / span, 1, high);
    // Gold fittings: a pair of rings at each shoulder, and one above each foot.
    const rings = [0.10, 0.60, 0.645].reduce((sum, at) => sum + smooth(0.011, 0.006, abs(high - at)), 0) * (1 - 0.45 * edge * edge);
    out[1] = max(band + bell(d, 1.55) * bow * 0.45, rings);
    out[2] = facet * 0.8;
    out[3] = cover[i];
  });
  return { lights, haze: blur(cover, w, h, 7) };
}

/** The gate in a palette's colors, with a soft light in its opening. */
function arch({ lights, haze }, palette) {
  const { edge } = palette, gate = lacquer(lights, palette).data;
  const { x: cx, y: cy, rx, ry } = ARCH;
  return shade(ARCH_W, ARCH_H, (x, y, out) => {
    const i = y * ARCH_W + x, j = i * 4;
    if (gate[j + 3] < 255) {
      if (haze[i] > 0) over(out, edge[0] / 255, edge[1] / 255, edge[2] / 255, haze[i] * 0.18);
      const ell = ((x + 0.5 - cx) / (rx * 0.62)) ** 2 + ((y + 0.5 - (cy - ry * 0.46)) / (ry * 0.42)) ** 2;
      if (ell < 1) {
        const veil = c => lerp(edge[c] / 255, 1, 0.42);
        over(out, veil(0), veil(1), veil(2), (1 - ell) ** 1.6 * 0.22 * ramp(0, 120, 378 - y));
      }
    }
    over(out, gate[j] / 255, gate[j + 1] / 255, gate[j + 2] / 255, gate[j + 3] / 255);
  });
}

// -------------------------------------------------------------- things that stand on the stones

/**
 * A lantern: four white boards around an open frame, a frosted glass cap, a
 * thin wooden base, and a warm light inside. It is drawn in the game's own view
 * of the ground, corner first like the stones, at four times its size.
 */
function lantern(lit) {
  const k = 4, w = 72 * k, h = 128 * k;
  const pic = { w, h, data: new Uint8ClampedArray(w * h * 4) };
  const at = ([x, z], y) => [w / 2 + x * 64 * k, h - 22 * k - z * 40 * k - y * 50 * k];
  const LEFT = [-0.46, 0], FRONT = [0, -0.46], RIGHT = [0.46, 0], BACK = [0, 0.46];
  const mix = (p, q, t) => [lerp(p[0], q[0], t), lerp(p[1], q[1], t)];
  const grow = (p, s) => [p[0] * s, p[1] * s];
  const wall = (p, q, y0, y1, color) => fill(pic, [at(p, y0), at(q, y0), at(q, y1), at(p, y1)], color);
  const slab = (scale, y0, y1, top, left, right) => {
    const [l, f, r, b] = [LEFT, FRONT, RIGHT, BACK].map(p => grow(p, scale));
    wall(l, f, y0, y1, left);
    wall(f, r, y0, y1, right);
    fill(pic, [l, f, r, b].map(p => at(p, y1)), top);
  };
  const FLOOR = 0.10, TOP = 1.62, CAP = 1.76;
  const c = lit ? {
    inner: [255, 222, 160, 255], low: [255, 240, 204, 255], edge: [255, 214, 140, 255],
    boards: [[226, 224, 220, 255], [246, 244, 238, 255]],
    base: [[170, 146, 116, 255], [128, 104, 80, 255], [150, 124, 96, 255]],
    cap: [[255, 238, 204, 235], [236, 196, 138, 225], [248, 216, 164, 225]],
    knob: [[255, 246, 224, 235], [240, 206, 150, 225], [250, 224, 178, 225]],
  } : {
    inner: [122, 132, 150, 255], low: [140, 150, 168, 255], edge: [112, 122, 140, 255],
    boards: [[150, 158, 172, 255], [176, 184, 198, 255]],
    base: [[104, 98, 96, 255], [78, 74, 76, 255], [90, 86, 88, 255]],
    cap: [[214, 226, 238, 215], [150, 166, 186, 200], [176, 192, 210, 200]],
    knob: [[226, 236, 246, 215], [160, 176, 196, 200], [186, 200, 218, 200]],
  };
  // The far boards, seen from inside through the open slots.
  for (const [p, q] of [[LEFT, BACK], [BACK, RIGHT]]) {
    for (const [a, b] of [[0, 0.44], [0.56, 1]]) {
      wall(mix(p, q, a), mix(p, q, b), FLOOR, TOP, c.inner);
      wall(mix(p, q, a), mix(p, q, b), FLOOR, FLOOR + 0.55, c.low);
    }
  }
  slab(1.04, 0, FLOOR, ...c.base);
  if (lit) lightLantern(pic, at([0, 0], FLOOR), 30 * k, [at(LEFT, FLOOR), at(FRONT, FLOOR), at(RIGHT, FLOOR), at(RIGHT, TOP), at(BACK, TOP), at(LEFT, TOP)]);
  // The near boards, their inner edges lit.
  for (const [p, q, color] of [[LEFT, FRONT, c.boards[0]], [FRONT, RIGHT, c.boards[1]]]) {
    for (const [a, b] of [[0, 0.32], [0.68, 1]]) wall(mix(p, q, a), mix(p, q, b), FLOOR, TOP, color);
    for (const t of [0.32, 0.68]) wall(mix(p, q, t), grow(mix(p, q, t), 0.86), FLOOR, TOP, c.edge);
  }
  // The cap, a small box on it, and a handle along its near left edge.
  slab(1.08, TOP, CAP, ...c.cap);
  slab(0.52, CAP, CAP + 0.08, ...c.knob);
  const handle = [0.22, 0.78].map(t => at(grow(mix(LEFT, FRONT, t), 0.86), CAP + 0.02));
  fill(pic, stroke(...handle, 2.4 * k), [214, 216, 220, 255]);
  return halve(halve(pic));
}

/** A pool of light on a lantern's base, and a warm haze inside it. */
function lightLantern({ w, h, data }, [cx, cy], radius, inside) {
  const mask = { w, h, data: new Uint8ClampedArray(w * h * 4) };
  fill(mask, inside, [0, 0, 0, 1]);
  for (let y = 0, i = 0; y < h; y++) {
    for (let x = 0; x < w; x++, i += 4) {
      const d = hypot(x + 0.5 - cx, y + 0.5 - cy);
      if (d >= radius && !mask.data[i + 3]) continue;
      const px = [data[i] / 255, data[i + 1] / 255, data[i + 2] / 255, data[i + 3] / 255], pool = [0, 0, 0, 0];
      addLight(pool, d, radius, [1, 0.93, 0.74, 0.95], 1.6);
      over(px, ...pool);
      if (mask.data[i + 3]) over(px, 1, 214 / 255, 150 / 255, 110 / 255);
      for (let c = 0; c < 4; c++) data[i + c] = px[c] * 255;
    }
  }
}

/** A cut crystal in white and grays, so a tint can turn it any color. */
function gem() {
  const k = 4, side = 192, cx = side / 2, cy = side / 2;
  let pic = { w: side * k, h: side * k, data: new Uint8ClampedArray((side * k) ** 2 * 4) };
  const facet = (points, value, alpha = 250) => fill(pic, points.map(([x, y]) => [(cx + x) * k, (cy + y) * k]), [value, value, value, alpha]);
  // From the tip down: the crown's corners, the girdle's, and the foot. Light comes from the upper left.
  const tip = [0, -78], foot = [0, 80];
  const crown = [[-22, -38], [0, -30], [22, -38]], girdle = [[-44, -14], [-17, 2], [17, 2], [44, -14]];
  facet([tip, crown[0], girdle[0]], 238);
  facet([tip, crown[1], crown[0]], 255);
  facet([tip, crown[2], crown[1]], 214);
  facet([tip, girdle[3], crown[2]], 168);
  facet([crown[0], girdle[1], girdle[0]], 208);
  facet([crown[0], crown[1], girdle[1]], 236);
  facet([crown[1], girdle[2], girdle[1]], 250);
  facet([crown[1], crown[2], girdle[2]], 190);
  facet([crown[2], girdle[3], girdle[2]], 150);
  facet([girdle[0], girdle[1], foot], 196);
  facet([girdle[1], girdle[2], foot], 164);
  facet([girdle[2], girdle[3], foot], 116);
  facet([[-13, 8], [-4, 8], [-2, 58]], 226); // light coming through
  for (const [p, q] of [[tip, crown[1]], [girdle[0], girdle[1]], [girdle[1], girdle[2]], [girdle[2], girdle[3]], [crown[0], crown[1]], [crown[1], crown[2]], [girdle[1], foot], [girdle[2], foot]]) {
    facet(stroke(p, q, 1.6), 255);
  }
  pic = halve(halve(pic));
  // A soft halo behind it, and a glint on its shoulder.
  return shade(side, side, (x, y, out) => {
    const dx = x + 0.5 - cx, dy = y + 0.5 - cy;
    addLight(out, hypot(dx, dy + 4), 84, [1, 1, 1, 0.55], 1.7);
    const i = (y * side + x) * 4;
    over(out, pic.data[i] / 255, pic.data[i + 1] / 255, pic.data[i + 2] / 255, pic.data[i + 3] / 255);
    const gx = dx + 22, gy = dy + 38;
    over(out, 1, 1, 1, min(1, bell(gx, 1.6) * bell(gy, 13) + bell(gy, 1.6) * bell(gx, 13) + bell(hypot(gx, gy), 4)));
  });
}

// -------------------------------------------------------------- lights and shadows

/** A picture of rings around its middle: `pixel` gets the distance from it, and the offsets. */
const around = (w, h, pixel) => shade(w, h, (x, y, out) => {
  const dx = x + 0.5 - w / 2, dy = y + 0.5 - h / 2;
  pixel(hypot(dx, dy), out, dx, dy);
});

const glow = () => around(256, 256, (d, out) => addLight(out, d, 123, [1, 1, 1, 1], 2.15));

const shadow = () => around(384, 160, (d, out) => addLight(out, d, 177, [0, 0, 0, 0.55], 1.35));

/** Black that thickens toward the edges, clear in the middle. */
const vignette = () => around(256, 256, (d, out) => { out[3] = smooth(0.30, 0.95, d / 128); });

/** A shock wave, hotter on its upper arc. */
const ring = () => around(256, 256, (d, out, dx, dy) => {
  out[0] = 1;
  out[1] = 0.96;
  out[2] = 0.90;
  out[3] = (1 - smooth(110, 120, d)) * smooth(76, 88, d) * (0.75 + 0.25 * clamp(0.5 - dy / 112));
});

/** A speck of light with a thin cross through it. */
const mote = () => around(64, 64, (d, out, dx, dy) => {
  if (dx === 0.5 && abs(dy) <= 28) { over(out, 1, 0.98, 0.94, 0.78); return; }
  if (dy === 0.5 && abs(dx) <= 28) { over(out, 1, 0.98, 0.94, 0.70); return; }
  addLight(out, d, 8, [1, 1, 1, 1], 1);
  addLight(out, d, 22, [1, 0.9, 0.75, 0.55], 2.4);
});

/** The spark: a hot middle in ever wider and redder light, with eight thin rays. */
function spark() {
  const side = 256, mid = side / 2;
  const rays = { w: side, h: side, data: new Uint8ClampedArray(side * side * 4) };
  for (let k = 0; k < 8; k++) {
    // The long rays first; the short ones lie between them.
    const long = k < 4, a = (k % 4) * PI / 2 + (long ? 0 : PI / 4), length = long ? 70 : 40, width = long ? 3.4 : 2.4;
    const c = cos(a), s = sin(a);
    fill(rays, [[mid + c * length, mid + s * length], [mid - s * width, mid + c * width], [mid + s * width, mid - c * width]], [255, 246, 232, long ? 130 : 80]);
  }
  const strength = blur(Float32Array.from({ length: side * side }, (_, i) => rays.data[i * 4 + 3] / 255), side, side, 1.25);
  const cover = blur(Float32Array.from({ length: side * side }, (_, i) => rays.data[i * 4 + 3] > 0 ? 1 : 0), side, side, 1.25);
  return shade(side, side, (x, y, out) => {
    const i = y * side + x, d = hypot(x + 0.5 - mid, y + 0.5 - mid);
    addLight(out, d, 122, [1, 0.36, 0.12, 0.22], 1.05);
    addLight(out, d, 70, [1, 0.52, 0.20, 0.72], 1.3);
    addLight(out, d, 34, [1, 0.80, 0.52, 1], 1.4);
    addLight(out, d, 13, [1, 0.98, 0.94, 1], 1.05);
    over(out, cover[i], cover[i] * 0.965, cover[i] * 0.91, strength[i]);
  });
}

// -------------------------------------------------------------- the sky and the hills

/**
 * Mountain ranges in gray, the farthest first, whose two ends meet. Each has a
 * `crest`, from 0 at the picture's top to 1 at its foot, how far it goes `up`
 * and down, how `rough` it is, and how bright its slopes are. The moon lights
 * the crests, and mist lies at the feet.
 */
function ranges(w, h, layers, mist) {
  const lines = layers.map(({ seed, crest, up, rough, trees = 0 }) => {
    const next = random(seed), waves = [];
    // The same number of whole waves in every layer of detail, so the ends meet.
    for (let k = 2; k < 90; k = Math.ceil(k * 1.45)) waves.push({ k, phase: next() * 2 * PI, size: (2 / k) ** rough });
    const total = waves.reduce((sum, wave) => sum + wave.size, 0);
    const forest = Array.from({ length: trees }, () => ({ x: next() * w, tall: 9 + 17 * next() ** 2 }));
    const line = Float32Array.from({ length: w }, (_, x) => {
      // Folding the waves turns round hills into peaks.
      const sum = waves.reduce((sum, { k, phase, size }) => sum + (1 - 2 * abs(sin((x / w * k) * PI + phase))) * size, 0) / total;
      return h * (crest - up * sum);
    });
    const ground = line.slice();
    for (const { x: at, tall } of forest) {
      const foot = ground[floor(at)] + 3, half = tall * 0.24;
      for (let x = Math.ceil(at - half); x <= at + half; x++) {
        const i = (x + w) % w, reach = 1 - abs(x - at) / half;
        line[i] = min(line[i], foot - tall * reach);
      }
    }
    // The light follows the lie of the land, not each stone and tree.
    const lie = Float32Array.from({ length: w }, (_, x) => (ground[(x + 14) % w] - ground[(x + w - 14) % w]) / 28);
    return { line, lean: lie.map(slope => 1 / hypot(1, slope)), facing: lie.map(slope => clamp(0.55 - slope * 0.9)) };
  });
  const depth = (i, x, y) => (y + 0.5 - lines[i].line[x]) * lines[i].lean[x];
  return shade(w, h, (x, y, out) => {
    let first = layers.length - 1;
    while (first > 0 && depth(first, x, y) < 0.8) first--;
    for (let i = first; i < layers.length; i++) {
      const deep = depth(i, x, y), cover = ramp(-0.8, 0.8, deep);
      if (cover === 0) continue;
      // Slopes that face the moon, at the left, catch more of it.
      const { value, lit } = layers[i], d = max(0, deep);
      const light = d > 300 ? value : value + lit * (exp(-d / 14) * lines[i].facing[x] + 0.16 * exp(-d / 70));
      over(out, light, light, light, cover);
    }
    out[3] *= 1 - smooth(mist, 1, (y + 0.5) / h);
  });
}

const farRanges = () => ranges(2048, 420, [
  { seed: 5, crest: 0.30, up: 0.26, rough: 1.05, value: 0.62, lit: 0.34 },
  { seed: 8, crest: 0.50, up: 0.24, rough: 0.95, value: 0.80, lit: 0.20 },
], 0.62);

const nearRanges = () => ranges(2048, 480, [
  { seed: 21, crest: 0.24, up: 0.15, rough: 1.25, value: 0.84, lit: 0.16, trees: 420 },
  { seed: 34, crest: 0.42, up: 0.13, rough: 1.4, value: 0.55, lit: 0.12, trees: 520 },
], 1);

/** A low, uneven band of mist. It is soft, so it is small and the game stretches it. */
function mist() {
  const w = 342, h = 86;
  const thick = new Float32Array(w * h);
  for (let y = 0; y < h; y++) {
    const band = sin((y + 0.5) / h * PI) ** 1.4;
    for (let x = 0; x < w; x++) thick[y * w + x] = band * (0.35 + 0.65 * hash(x, y)) * (0.65 + 0.35 * sin((x + 0.5) / w * PI)) * 0.55;
  }
  const soft = blur(thick, w, h, 2);
  return shade(w, h, (x, y, out) => { out.fill(1, 0, 3); out[3] = soft[y * w + x]; });
}

/**
 * A full moon of rock: dark seas, mountain ranges, craters with bright rims, and
 * rays from a young crater, lit from the upper left. The far side fades into the sky.
 */
function moon() {
  const n = 640, half = n / 2, next = random(29), between = (a, b) => lerp(a, b, next());
  const height = new Float32Array(n * n), albedo = new Float32Array(n * n);
  const inside = new Uint8Array(n * n);

  // Dark seas in the low places, and mountain ranges in the high ones.
  const patches = 160, land = layeredNoise(3, 11, 5);
  const where = (from, to) => {
    const map = blur(Float32Array.from({ length: patches ** 2 }, (_, i) => ramp(from, to, land((i % patches) / patches, floor(i / patches) / patches))), patches, patches, 1.6);
    return (x, y) => {
      const px = clamp(x * patches - 0.5, 0, patches - 1.001), py = clamp(y * patches - 0.5, 0, patches - 1.001);
      const ix = px | 0, iy = py | 0, i = iy * patches + ix;
      return lerp(lerp(map[i], map[i + 1], px - ix), lerp(map[i + patches], map[i + patches + 1], px - ix), py - iy);
    };
  };
  const maria = where(0.49, 0.43), highlands = where(0.51, 0.62);
  const mottle = layeredNoise(24, 3, 4), ridges = layeredNoise(10, 51, 5, true), bendX = layeredNoise(4, 41, 3), bendY = layeredNoise(4, 43, 3);
  for (let y = 0, i = 0; y < n; y++) {
    for (let x = 0; x < n; x++, i++) {
      if (hypot(x + 0.5 - half, y + 0.5 - half) > half) continue;
      inside[i] = 1;
      const fx = x / n, fy = y / n, range = highlands(fx, fy) * 0.38;
      // The seas are dark and smooth.
      albedo[i] = (0.78 + 0.12 * mottle(fx, fy)) * (1 - 0.26 * maria(fx, fy));
      if (range < 0.004) continue;
      height[i] = range * (0.35 + ridges(fx + 0.06 * (bendX(fx, fy) - 0.5), fy + 0.06 * (bendY(fx, fy) - 0.5))) * 1.6;
      albedo[i] *= 1 - 0.10 * range;
    }
  }

  // Craters: a bowl with a raised, bright rim.
  for (let k = 0; k < 300; k++) {
    const cx = between(-1, 1), cy = between(-1, 1), size = min(0.012 / between(0.08, 1) ** 0.9, 0.09);
    if (hypot(cx, cy) > 1) continue;
    const px = (cx + 1) * half, py = (cy + 1) * half, r = size * half, reach = r * 1.6;
    for (let y = max(0, floor(py - reach)); y < min(n, py + reach); y++) {
      for (let x = max(0, floor(px - reach)); x < min(n, px + reach); x++) {
        const d = hypot(x + 0.5 - px, y + 0.5 - py) / r, bowl = max(0, 1 - d * d), rim = bell(d - 1, 0.16), i = y * n + x;
        height[i] += size * 7 * (0.45 * rim - bowl);
        albedo[i] = albedo[i] * (1 - 0.08 * bowl) + 0.08 * rim;
      }
    }
  }

  const rays = Array.from({ length: 24 }, () => ({ angle: between(-PI, PI), width: between(0.015, 0.045), length: between(0.4, 1.1) }));
  const slope = n * 0.02 * 0.5;
  return halve(shade(n, n, (x, y, out) => {
    const i = y * n + x;
    if (!inside[i]) return;
    const u = (x + 0.5 - half) / (half - 2.5), v = (y + 0.5 - half) / (half - 2.5), r = hypot(u, v);
    // A young crater with bright rays, low on the face.
    const du = u - 0.18, dv = v - 0.56, far = hypot(du, dv);
    let bright = 0;
    if (far < 1.1) {
      const angle = Math.atan2(dv, du);
      for (const ray of rays) {
        const off = abs(angle - ray.angle), turn = min(off, 2 * PI - off);
        if (turn < ray.width * 3 && far < ray.length) bright += bell(turn, ray.width) * (1 - far / ray.length);
      }
    }
    const face = albedo[i] + (far > 0.03 ? 0.08 * min(1, bright) : 0) + 0.18 * bell(far, 0.022);
    const lit = relief((height[i + 1] - height[i - 1]) * slope, (height[i + n] - height[i - n]) * slope, 0.25, 1.6);
    const phase = smooth(0, 1, (u * -0.6 + v * -0.8 + 0.80) / 1.10);
    const limb = sqrt(max(0, 1 - r * r));
    const value = face * (0.84 + 0.16 * limb ** 0.6) * (0.55 + 0.45 * lit) * 1.22 * (0.35 + 0.65 * phase);
    // Shadows lean blue, not black.
    const dark = max(0, 1 - lit);
    out[0] = value * lerp(0.96, 0.70, dark);
    out[1] = value * lerp(0.97, 0.78, dark);
    out[2] = value * lerp(1, 0.94, dark);
    out[3] = smooth(0, 0.07, 1 - r) * (0.10 + 0.90 * phase);
  }));
}
// -------------------------------------------------------------- all of them

/** A lacquered thing in every palette, by name. */
const inEachPalette = (name, paint) => Object.fromEntries(Object.entries(PALETTES).map(([act, palette]) => [`${name}_${act}`, paint(palette)]));

/** Every picture by name, in sets that take about as long as each other, so they can be drawn side by side. */
export const SETS = [
  () => {
    const gate = lacquerArch();
    return inEachPalette('arch', palette => arch(gate, palette));
  },
  () => {
    const { rock, glow } = rift();
    return { bomb_rock: rock, bomb_glow: glow, stone_rim: stoneRim(), tether_face: tetherFace(), spark: spark() };
  },
  () => ({ moon: moon(), mist: mist() }),
  () => {
    const stone = lacquerStone();
    return {
      ...inEachPalette('tile', palette => lacquer(stone, palette)),
      ridge_far: farRanges(), ridge_near: nearRanges(),
      lantern_off: lantern(false), lantern_on: lantern(true),
      gem: gem(), glow: glow(), mote: mote(), ring: ring(), shadow: shadow(), vignette: vignette(),
    };
  },
];
