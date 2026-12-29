// One frame's worth of things to draw, written straight into the arrays that
// go to the GPU. Both renderers draw it the same way: the sky, then the back
// layer, the flat marks, the front layer and the HUD.

import { PLANE_FLOATS } from './marks.js';

/** Per sprite: center, size, uv, color, then rotation, quiet or radius, mode, unused. */
export const SPRITE_FLOATS = 16;
export const MAX_SPRITES = 2048; // in each batch
export const MAX_PLANE = 8192;

/** How the sprite shader treats a sprite. */
export const PLAIN = 0;
export const QUIET = 1; // takes the shine off a stone, by the amount given
export const ROUND = 2; // a flat box with rounded corners, of the radius given

/** Texture numbers. There are four of TILE and ARCH, one for each set of colors. */
export const TEX = { PROPS: 0, FONT: 1, TILE: 2, ARCH: 6, FAR: 10, NEAR: 11, MIST: 12 };

/** Sprites sharing one blend mode, in draw order. */
class Batch {
  constructor(add) {
    this.add = add;
    this.data = new Float32Array(MAX_SPRITES * SPRITE_FLOATS);
    this.clear();
  }

  clear() {
    this.count = 0;
    this.runs = []; // stretches that share a texture
  }

  push(tex, x, y, w, h, uv, color, rot, quiet, mode) {
    if (this.count === MAX_SPRITES) return;
    const d = this.data;
    let i = this.count * SPRITE_FLOATS;
    d[i++] = x; d[i++] = y; d[i++] = w; d[i++] = h;
    d[i++] = uv[0]; d[i++] = uv[1]; d[i++] = uv[2]; d[i++] = uv[3];
    d[i++] = color[0]; d[i++] = color[1]; d[i++] = color[2]; d[i++] = color[3];
    d[i++] = rot; d[i++] = quiet; d[i] = mode;
    const run = this.runs.at(-1);
    if (run?.tex === tex) run.count++;
    else this.runs.push({ tex, first: this.count, count: 1 });
    this.count++;
  }
}

/** Solid sprites first, then the ones that add light. */
class Layer {
  constructor() {
    this.solid = new Batch(false);
    this.light = new Batch(true);
  }
}

export class Frame {
  constructor() {
    this.back = new Layer();
    this.front = new Layer();
    this.hud = new Layer();
    this.batches = [this.back, this.front, this.hud].flatMap(l => [l.solid, l.light]);
    this.plane = new Float32Array(MAX_PLANE * PLANE_FLOATS);
    this.planeCount = 0;
    // view, camera, stone size, anchor, shake, zoom and seconds: two numbers each.
    this.cam = new Float32Array(12);
    // resolution, seconds, unused, top, bottom, moon, glow, moon center, moon radius, grain.
    this.sky = new Float32Array(24);
  }

  clear() {
    for (const batch of this.batches) batch.clear();
    this.planeCount = 0;
  }

  addPlane(verts) {
    const n = verts.length / PLANE_FLOATS;
    if (this.planeCount + n > MAX_PLANE) return;
    this.plane.set(verts, this.planeCount * PLANE_FLOATS);
    this.planeCount += n;
  }
}
