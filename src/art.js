// Pictures and letters are laid out in textures once, while the game loads.
// Drawing later only places rectangles.

const PROPS = ['spark', 'glow', 'gem', 'bomb_rock', 'bomb_glow', 'stone_rim', 'tether_face', 'lantern_off', 'lantern_on', 'shadow', 'ring', 'mote', 'kanji', 'moon', 'vignette'];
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

async function picture(name) {
  const res = await fetch(new URL(`../assets/sprites/${name}.png`, import.meta.url));
  if (!res.ok) throw new Error(`Could not load ${name}.png`);
  return createImageBitmap(await res.blob(), { premultiplyAlpha: 'none', colorSpaceConversion: 'none' });
}

/** A square canvas, `size` pixels a side. */
function canvas2d(size) {
  const canvas = document.createElement('canvas');
  canvas.width = canvas.height = size;
  const g = canvas.getContext('2d');
  g.fillStyle = '#fff';
  return { canvas, g };
}

function drawProps(images) {
  const white = canvas2d(4); // for flat panels
  white.g.fillRect(0, 0, 4, 4);
  const shelf = new Shelf(), uv = {}, parts = [];
  for (const [name, source] of [...PROPS.map((name, i) => [name, images[i]]), ['white', white.canvas]]) {
    const at = shelf.place(source.width, source.height);
    uv[name] = at.uv;
    parts.push({ source, x: at.x, y: at.y });
  }
  return { uv, texture: { w: ATLAS, h: ATLAS, parts } };
}

function drawLetters() {
  const { canvas, g } = canvas2d(ATLAS);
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

export async function loadArt() {
  const [images] = await Promise.all([
    Promise.all([...PROPS, ...PICTURES].map(picture)),
    document.fonts.load('500 48px Inter'),
    document.fonts.load('700 48px Inter'),
  ]);
  const props = drawProps(images);
  const letters = drawLetters();
  const pictures = images.slice(PROPS.length).map(source => ({ w: source.width, h: source.height, parts: [{ source, x: 0, y: 0 }] }));
  return {
    uv: props.uv,
    type: new Type(letters.glyphs),
    textures: [props.texture, letters.texture, ...pictures],
  };
}
