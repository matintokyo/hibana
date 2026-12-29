// The game's colors. Each is red, green, blue and alpha, from 0 to 1.

const hex = n => [(n >> 16 & 255) / 255, (n >> 8 & 255) / 255, (n & 255) / 255, 1];
/** The same color at another alpha. */
export const fade = (c, a) => [c[0], c[1], c[2], a];
/** The same color, darker. */
export const dim = (c, k) => [c[0] * k, c[1] * k, c[2] * k, c[3]];

export const WHITE = [1, 1, 1, 1];
export const CREAM = [0.965, 0.945, 0.906, 1];
export const GOLD = [0.941, 0.839, 0.612, 1];
export const ROSE = [1, 0.690, 0.537, 1];
export const GLOW = hex(0xFFD0A4);
export const FIRE = hex(0xFFB060);
export const BORDER = hex(0xE8C36A);

export const GEMS = [0xF6F1E7, 0xF0D69C, 0xFFB089, 0x9EE7E0, 0xD7B6F5, 0xFF9A62, 0x8FCB9B].map(hex);

/** The sky and hills change at every gate and repeat every four: night, tide, storm, ember. */
const ACTS = [
  { top: 0x0B1224, bottom: 0x06070E, moon: 0xF4EEE2, glow: 0x7896D6, edge: 0xF0D69C, far: 0x243656, near: 0x101624, mist: 0x9AADD0 },
  { top: 0x071820, bottom: 0x050E12, moon: 0xD9F6F0, glow: 0x4EC8C0, edge: 0xB8F0E4, far: 0x12343A, near: 0x081416, mist: 0x8ED0C8 },
  { top: 0x140C22, bottom: 0x090610, moon: 0xF0E2FF, glow: 0xA878DC, edge: 0xE4C8FF, far: 0x2A1844, near: 0x120818, mist: 0xC0A8E0 },
  { top: 0x1C0C0E, bottom: 0x0C0708, moon: 0xFFE2CC, glow: 0xFF7840, edge: 0xFFC090, far: 0x3A1814, near: 0x160A0A, mist: 0xE0A090 },
].map(act => Object.fromEntries(Object.entries(act).map(([k, v]) => [k, hex(v)])));

export const actOf = gate => ACTS[gate % 4];
