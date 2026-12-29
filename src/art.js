// Pictures and letters are laid out in textures once, while the game loads.
// Drawing later only places rectangles.

import { SETS } from './pictures.js';

const PROPS = ['spark', 'glow', 'gem', 'bomb_rock', 'bomb_glow', 'stone_rim', 'tether_face', 'lantern_off', 'lantern_on', 'shadow', 'ring', 'mote', 'moon', 'vignette'];
const ACTS = ['night', 'tide', 'storm', 'ember'];
/** The order of the textures. It matches TEX in frame.js, after the props and the letters. */
const PICTURES = [...ACTS.map(a => `tile_${a}`), ...ACTS.map(a => `arch_${a}`), 'ridge_far', 'ridge_near', 'mist'];

const ATLAS = 2048;
/** Letters are drawn this many times larger than they are shown at zoom 1. */
const SCALE = 3;
export const SIZES = [16, 20, 22, 26, 32, 48, 64];
const CHARS = ' ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789.,\'"!?-:;/&+×·%()[]—–…';
const DIGITS = '0123456789×.+-% ';
/** Inter's line height, in ems. */
const LINE = (1984 + 494) / 2048;

/** Packs rectangles in rows, one pixel apart. */
class Shelf {
  x = 1; y = 1; row = 0;
  place(w, h) {
    if (this.x + w + 1 > ATLAS) {
      this.x = 1;
      this.y += this.row + 1;
      this.row = 0;
    }
    if (this.y + h + 1 > ATLAS) throw new Error('The atlas is full');
    const at = { x: this.x, y: this.y, uv: [this.x / ATLAS, this.y / ATLAS, (this.x + w) / ATLAS, (this.y + h) / ATLAS] };
    this.x += w + 1;
    this.row = Math.max(this.row, h);
    return at;
  }
}

/** Draws every picture, each set in a worker of its own. */
async function drawPictures() {
  const sets = await Promise.all(SETS.map((_, set) => new Promise((resolve, reject) => {
    const worker = new Worker(new URL('./pictures-worker.js', import.meta.url), { type: 'module' });
    worker.onmessage = ({ data }) => { worker.terminate(); resolve(data); };
    worker.onerror = () => reject(new Error('Could not draw the pictures.'));
    worker.postMessage(set);
  })));
  return Object.assign({}, ...sets);
}

function packProps(pictures) {
  const white = { w: 4, h: 4, data: new Uint8ClampedArray(64).fill(255) }; // for flat panels
  const shelf = new Shelf(), uv = {}, parts = [];
  for (const [name, source] of [...PROPS.map(name => [name, pictures[name]]), ['white', white]]) {
    const at = shelf.place(source.w, source.h);
    uv[name] = at.uv;
    parts.push({ source, x: at.x, y: at.y });
  }
  return { uv, texture: { w: ATLAS, h: ATLAS, parts } };
}

function drawLetters() {
  const canvas = document.createElement('canvas');
  canvas.width = canvas.height = ATLAS;
  const g = canvas.getContext('2d');
  g.fillStyle = '#fff';
  const shelf = new Shelf();
  const glyphs = {};
  for (const size of SIZES) {
    g.font = `${size >= 32 ? 700 : 500} ${size * SCALE}px Inter`;
    const set = glyphs[size] = new Map();
    for (const ch of size >= 64 ? DIGITS : CHARS) {
      const m = g.measureText(ch);
      const left = Math.floor(-m.actualBoundingBoxLeft), right = Math.ceil(m.actualBoundingBoxRight);
      const up = Math.ceil(m.actualBoundingBoxAscent), down = Math.ceil(m.actualBoundingBoxDescent);
      const w = right - left, h = up + down;
      const glyph = { advance: m.width / SCALE, uv: null };
      if (ch !== ' ') {
        const at = shelf.place(w, h);
        g.fillText(ch, at.x - left, at.y + up);
        // Where the letter's box sits from the pen and the baseline.
        Object.assign(glyph, { uv: at.uv, x: left / SCALE, y: -up / SCALE, w: w / SCALE, h: h / SCALE });
      }
      set.set(ch, glyph);
    }
  }
  return { glyphs, texture: { w: ATLAS, h: ATLAS, parts: [{ source: canvas, x: 0, y: 0 }] } };
}

/** The letters' sizes and places, for measuring and setting text. */
export class Type {
  constructor(glyphs) { this.glyphs = glyphs; }
  lineHeight(size) { return size * LINE; }
  glyph(ch, size) { return this.glyphs[size].get(ch); }
  measure(text, size) {
    let w = 0;
    for (const ch of text) w += this.glyph(ch, size)?.advance ?? size * 0.4;
    return w;
  }
}

/** A texture's parts are pictures, which hold their own pixels, or a canvas. */
export async function loadArt() {
  const [pictures] = await Promise.all([
    drawPictures(),
    document.fonts.load('500 48px Inter'),
    document.fonts.load('700 48px Inter'),
  ]);
  const props = packProps(pictures), letters = drawLetters();
  return {
    uv: props.uv,
    type: new Type(letters.glyphs),
    textures: [
      props.texture,
      letters.texture,
      ...PICTURES.map(name => pictures[name]).map(source => ({ w: source.w, h: source.h, parts: [{ source, x: 0, y: 0 }] })),
    ],
  };
}
