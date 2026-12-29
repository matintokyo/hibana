// Draws a session: the sky and hills, the stones and what stands on them, the
// spark and its effects, then the HUD and the menus. Everything ends up as
// rectangles in a Frame, which the renderer hands to the GPU.

import { TEX, PLAIN, QUIET, ROUND } from './frame.js';
import { PIX_X, PIX_Z, WAVE_TIME, clamp, smooth } from './session.js';
import { PERFECT_DIST } from './sim.js';
import { tether, zone } from './marks.js';
import { TABS, ranked } from './save.js';
import { LESSONS, PRACTICE } from './lessons.js';
import { WHITE, CREAM, GOLD, ROSE, BORDER, GEMS, actOf, fade, dim } from './colors.js';

const FULL = [0, 0, 1, 1];

/**
 * In the dark, stones near the spark keep AMBIENT_NEAR of their light, fading
 * to AMBIENT_EDGE toward the screen's edges, so the track ahead can be read
 * while the edges close in. INNER and OUTER are where that fade starts and
 * ends, as shares of the screen's height from the spark. The spark lights the
 * stones right around it, and the lantern just passed lights its neighbors.
 * Those distances are in stones.
 */
const AMBIENT_NEAR = 0.80, AMBIENT_EDGE = 0.35, AMBIENT_INNER = 0.28, AMBIENT_OUTER = 0.66;
const LANTERN_NEAR = 1.6, LANTERN_NEAR_REACH = 3.4;
const SPARK_FULL = 2.6, SPARK_REACH = 4.8;
/** How bright the spark's own light is in full darkness. Near a lantern it is 1. */
const SPARK_DARK = 0.46;
/** The sky and hills darken only to this. */
const SKY_FLOOR = 0.75;
/** How dark the edges of the sky and hills get in full darkness. */
const VIGNETTE = 0.40;
/** The moon's radius, as a share of the screen's height. */
const MOON_RADIUS = 0.045;
/** The lantern picture's size on screen, before the camera zoom. */
const LANTERN_SCALE = 0.5;
/** How far the lantern's footprint hangs above its stone, before zoom. */
const LANTERN_LIFT = 10;
/** How far below the picture's middle its footprint is, in picture pixels. */
const LANTERN_FOOT = 42;
/** The gate arch's size on screen, for a stone of radius 1, before zoom. */
const ARCH_SCALE = 0.295;
/** The seven gem sockets, in pixels. */
const SOCKET = 18, SOCKET_GAP = 6, SOCKET_TOP = 156;

const { sin, max, min, abs, PI } = Math;

export class Painter {
  constructor(art) {
    this.uv = art.uv;
    this.type = art.type;
    this.meshes = new Map(); // Tether marks, kept until the hold or the fade changes
    this.motes = Array.from({ length: 18 }, () => {
      const r = Math.random;
      return { x: r(), y: r() * 0.62, speed: 0.006 + r() * 0.012, size: 64 * (0.08 + r() * 0.14), a: 0.12 + r() * 0.26, phase: r() * 2 * PI };
    });
  }

  paint(session, frame) {
    const s = this.s = session;
    this.frame = frame;
    this.w = s.view.w;
    this.h = s.view.h;
    this.act = actOf(s.run.gate);
    // How lit the sky and hills are.
    this.sky = SKY_FLOOR + (1 - SKY_FLOOR) * s.env;
    this.sparkAt = s.project(s.run.px, s.run.pz);
    frame.clear();
    s.buttons = [];
    frame.cam.set([this.w, this.h, s.camX, s.camZ, PIX_X, PIX_Z, this.w * 0.5, this.h * s.anchorY, ...s.shake, s.zoom, s.time]);
    this.backdrop();
    this.stones();
    this.arches();
    this.tethers();
    this.trail();
    this.spark();
    this.effects();
    this.hud();
  }

  // -------------------------------------------------------------- rectangles and text

  /** Something from a texture, centered on x, y. `look` may set rot, uv, and mode with its amount. */
  sprite(batch, tex, x, y, w, h, color, { uv = FULL, rot = 0, amount = 0, mode = PLAIN } = {}) {
    if (color[3] < 0.015 || w < 0.4 || h < 0.4) return;
    const hw = w * 0.5 + 4, hh = h * 0.5 + 4;
    if (x + hw < 0 || y + hh < 0 || x - hw > this.w || y - hh > this.h) return;
    batch.push(tex, x, y, w, h, uv, color, rot, amount, mode);
  }

  /** One of the small pictures, by name. */
  prop(batch, name, x, y, w, h, color, rot = 0) {
    this.sprite(batch, TEX.PROPS, x, y, w, h, color, { uv: this.uv[name], rot });
  }

  /** A flat box with rounded corners, from its top left. */
  box(x, y, w, h, color, radius) {
    this.sprite(this.frame.hud.solid, TEX.PROPS, x + w * 0.5, y + h * 0.5, w, h, color, { uv: this.uv.white, amount: radius, mode: ROUND });
  }

  /** Darkens the scene behind a menu. */
  shade(a) { this.box(-2, -2, this.w + 4, this.h + 4, [0, 0, 0, a], 0); }

  /** A line of text with a soft shadow. `align` is 0 for left, 0.5 for centered, 1 for right. */
  text(layer, text, size, x, y, color, align = 0.5, scale = 1) {
    if (color[3] < 0.02) return;
    text = String(text);
    x -= this.type.measure(text, size) * scale * align;
    this.letters(layer, text, size, x + 1.2, y + 1.4, [0.02, 0.03, 0.06, color[3] * 0.72], scale);
    this.letters(layer, text, size, x, y, color, scale);
  }

  letters(layer, text, size, x, y, color, scale) {
    const baseline = y + this.type.lineHeight(size) * 0.82 * scale;
    for (const ch of text) {
      const g = this.type.glyph(ch, size);
      if (g?.uv) {
        this.sprite(layer.solid, TEX.FONT, x + (g.x + g.w * 0.5) * scale, baseline + (g.y + g.h * 0.5) * scale, g.w * scale, g.h * scale, color, { uv: g.uv });
      }
      x += (g?.advance ?? size * 0.4) * scale;
    }
  }

  label(text, size, x, y, color, align, scale) { this.text(this.frame.hud, text, size, x, y, color, align, scale); }

  /** Text wrapped to a width. An empty line is a shorter gap. Returns its height. */
  block(text, size, x, y, width, color) {
    const lh = this.type.lineHeight(size), top = y;
    for (const line of wrap(this.type, text, size, width)) {
      if (line) this.label(line, size, x, y, color, 0);
      y += line ? lh : lh * 0.55;
    }
    return y - top;
  }

  button(id, label, x, y, w, h, gold = false) {
    this.s.buttons.push({ id, x, y, w, h });
    this.box(x, y, w, h, gold ? BORDER : CREAM, 10);
    this.box(x + 2, y + 2, w - 4, h - 4, gold ? [0.16, 0.11, 0.05, 0.94] : [0.06, 0.07, 0.10, 0.88], 8);
    this.label(label, 20, x + w * 0.5, y + h * 0.5 - 12, CREAM);
  }

  // -------------------------------------------------------------- light and fading

  /** How lit a point on the track is, up to 1. */
  lightAt(x, z) {
    const { run, env, lightZ, dark } = this.s;
    if (!dark) return 1;
    // Darker toward the screen's edges than around the spark.
    const at = this.s.project(x, z);
    const off = Math.hypot(at[0] - this.sparkAt[0], at[1] - this.sparkAt[1]) / this.h;
    const floor = AMBIENT_NEAR + (AMBIENT_EDGE - AMBIENT_NEAR) * smooth(AMBIENT_INNER, AMBIENT_OUTER, off);
    const scene = floor + (1 - floor) * env;
    const lantern = lightZ > 0 ? 1 - smooth(LANTERN_NEAR, LANTERN_NEAR_REACH, abs(z - lightZ)) : 0;
    const d = Math.hypot(x - run.px, z - run.pz);
    const spark = (1 - smooth(SPARK_FULL, SPARK_REACH, d)) * (SPARK_DARK + (1 - SPARK_DARK) * env);
    return max(scene, lantern, spark);
  }

  /** Stones fade in far ahead and fade out behind. */
  distanceFade(ahead) {
    if (ahead > 7.2) return clamp(1 - (ahead - 7.2) / 3.4, 0, 1);
    if (ahead < -1.5) return clamp((ahead + 3.1) / 1.6, 0, 1);
    return 1;
  }

  /** The track fades out near the top of the screen, where the score or a card's text sits. */
  skyBand(y) {
    const { phase, onCard } = this.s;
    const cutoff = phase === 'title' || phase === 'scores' || onCard ? 0.30 : phase === 'over' ? 0.04 : 0.15;
    return clamp((y - this.h * cutoff) / 54, 0, 1);
  }

  // -------------------------------------------------------------- sky and hills

  backdrop() {
    const { w, h, act, sky, frame } = this, { time, env, dark } = this.s;
    const { solid, light } = frame.back;
    const moonX = w * (0.14 + sin(time * 0.05) * 0.006), moonY = h * 0.10; // it drifts a little
    const moon = dim(act.moon, 0.55 + 0.45 * sky);
    frame.sky.set([w, h, time, 0, ...dim(act.top, sky), ...dim(act.bottom, sky), ...moon, ...dim(act.glow, sky), moonX / w, moonY / h, MOON_RADIUS, 0.008]);
    // The moon is a square picture, so it is round on any screen.
    const side = 2 * MOON_RADIUS * h;
    this.prop(solid, 'moon', moonX, moonY, side, side, moon);
    this.ridge(TEX.FAR, 420, dim(act.far, sky), h * 0.40, h * 0.38, 16);
    this.ridge(TEX.NEAR, 480, dim(act.near, sky), h * 0.52, h * 0.48, 30);
    // As the dark comes in, the edges of the sky and hills close in around the spark.
    if (dark && env < 0.999) {
      const reach = 2 * max(h * 0.8, w * 0.6);
      this.prop(solid, 'vignette', ...this.sparkAt, reach, reach, fade(WHITE, VIGNETTE * (1 - env)));
    }
    this.sprite(solid, TEX.MIST, w * 0.5 + sin(time * 0.15) * 12, h * 0.82, w * 1.35, w * 1.35 * 0.28, fade(dim(act.mist, sky), 0.16));
    for (const m of this.motes) {
      const x = (m.x + m.speed * time) % 1, y = m.y + sin(time * 0.6 + m.phase) * 0.008;
      const twinkle = 0.65 + 0.35 * sin(time * 1.4 + m.phase);
      this.prop(light, 'mote', x * w, y * h, m.size, m.size, [1, 0.93, 0.84, m.a * twinkle * sky]);
    }
  }

  /** A row of hills, repeated across the screen. It moves less than the track, so it looks far away. */
  ridge(tex, pictureH, tint, height, top, parallax) {
    const width = 2048 * height / pictureH, span = width - 8;
    let scroll = this.s.camX * parallax % span;
    if (scroll < 0) scroll += span;
    for (let x = -scroll - 24; x < this.w; x += span) {
      this.sprite(this.frame.back.solid, tex, x + width * 0.5, top + height * 0.5, width, height, tint);
    }
  }

  // -------------------------------------------------------------- the track

  stones() {
    const { s, frame } = this, { run } = s, { solid, light: glow } = frame.back;
    // Lit lanterns stay in view behind the spark, so reach further back. The
    // Points and bonus card counts stones: it shows every stone passed but the
    // starting one, which scores nothing.
    const counting = s.onCard && s.subject === 'start';
    const first = counting ? 1 : run.nextIndex - 16;
    // Farther stones first, so nearer ones cover them.
    const stones = [...run.stones(first, run.nextIndex + 14)].sort((a, b) => b.z - a.z);
    const rifts = [];
    for (const p of stones) {
      const [x, y] = s.project(p.x, p.z), ahead = p.z - run.pz, band = this.skyBand(y);
      let seen = (counting ? 1 : this.distanceFade(ahead)) * band;
      if (p.gateTo > 0 && ahead > -0.4) seen = max(seen, 0.92);
      // A lantern passed keeps shining until it leaves the screen, and one
      // ahead shows before its stone does, so it can be seen coming.
      if (p.lantern && ahead < 0) seen = max(seen, band);
      if (seen < 0.02 && !(p.lantern && ahead > 0)) continue;

      const light = this.lightAt(p.x, p.z), hot = s.ignite.get(p.i) ?? 0;
      const scale = 0.25 * p.r * s.zoom * (1 + 0.075 * hot), w = 512 * scale, h = 320 * scale;
      this.prop(solid, 'shadow', x, y + 16 * s.zoom, w * 1.25, h * 0.62, [0, 0, 0, 0.40 * seen * light]);
      // Stones lose their shine as the dark comes in.
      this.sprite(solid, TEX.TILE + run.gate % 4, x, y, w, h, [light, light, light, seen], light < 1 ? { amount: 1 - light, mode: QUIET } : {});
      // A Tether stone keeps its edge, with smoked glass inside it.
      if (p.lineId !== 0) this.prop(solid, 'tether_face', x, y, w, h, fade(dim(WHITE, max(light, 0.4)), seen));
      if (hot > 0.02) {
        const g = 256 * 0.62 * s.zoom * (1 + hot * 0.25);
        this.prop(glow, 'glow', x, y - 2, g, g * 0.72, fade(this.act.edge, min(1, hot * 0.85) * seen * light));
      }
      const passed = p.i < run.nextIndex, visible = ahead > 0 ? band : seen;
      if (p.bomb) rifts.push(this.rift(p.i, x, y, w, h, passed, visible, light));
      if (p.gem >= 0 && !passed) this.gem(p, x, y, visible, max(light, 0.4));
      if (p.lantern && p.gateTo === 0) this.lantern(p.i, x, y, passed ? seen : max(seen, band));
    }
    // A Rift's edge glows in its color. It is drawn after every stone, so the
    // stone before it, which is nearer, does not cover half of it.
    for (const { x, y, w, h, tint, pulse, visible } of rifts) {
      this.prop(solid, 'stone_rim', x, y, w, h, fade(tint, 0.9 * visible));
      this.prop(glow, 'stone_rim', x, y, w, h, fade(dim(tint, 0.6 * pulse), visible));
    }
  }

  /** A mine set into the stone, red until it is hopped, then green. Its magma lights itself, so it reads in the dark. */
  rift(i, x, y, w, h, passed, visible, light) {
    const { solid, light: glow } = this.frame.back;
    const pulse = 0.82 + 0.18 * sin(this.s.time * 4.2 + i);
    const tint = passed ? [0.30, 1, 0.45, 1] : [1, 0.30, 0.12, 1];
    this.prop(solid, 'bomb_rock', x, y, w, h, fade(dim(WHITE, max(light, 0.5)), visible));
    this.prop(glow, 'bomb_glow', x, y, w, h, fade(dim(tint, pulse), visible));
    this.prop(glow, 'glow', x, y, w * 1.15, h * 1.15, fade(tint, 0.15 * pulse * visible));
    return { x, y, w, h, tint, pulse, visible };
  }

  gem(p, x, y, visible, shine) {
    const { solid, light } = this.frame.back, { time, zoom } = this.s;
    y += sin(time * 2.6 + p.i) * 2.6 - 30 * zoom;
    const g = 256 * 0.72 * zoom, side = 192 * 0.40 * zoom;
    this.prop(light, 'glow', x, y, g, g, fade(GEMS[p.gem], 0.62 * visible * shine));
    this.prop(solid, 'gem', x, y, side, side, fade(dim(GEMS[p.gem], shine), visible), sin(time * 0.7 + p.i) * 0.12);
  }

  /**
   * A lantern hanging over the center of stone `i`, dark until the spark
   * passes it. `cordFrom` ties it to a screen height, as under a gate.
   */
  lantern(i, x, y, seen, cordFrom) {
    const { solid, light } = this.frame.back, { time, zoom, run } = this.s;
    const lit = i < run.nextIndex, k = LANTERN_SCALE * zoom, w = 72 * k, h = 128 * k;
    const cy = y - LANTERN_LIFT * zoom + sin(time * 1.6 + i) * 1.2 * zoom - LANTERN_FOOT * k;
    const warm = [1, 0.84, 0.56, 1];
    // Light on the stone right under it, so it reads as over the center.
    if (lit) this.prop(light, 'glow', x, y, 96 * zoom, 60 * zoom, fade(warm, 0.55 * seen));
    else this.prop(solid, 'shadow', x, y, 40 * zoom, 25 * zoom, [0, 0, 0, 0.35 * seen]);
    if (cordFrom !== undefined) {
      const end = cy - h * 0.5 + 12 * k;
      this.prop(solid, 'white', x, (cordFrom + end) * 0.5, 1.6 * zoom, end - cordFrom, [0.85, 0.86, 0.88, seen]);
    }
    if (lit) {
      const flicker = 0.92 + 0.08 * sin(time * 9 + i);
      this.prop(light, 'glow', x, cy, 150 * zoom, 150 * zoom, fade(warm, 0.55 * seen * flicker));
    } else {
      // Unlit, it gives a faint white glow that breathes, so it can be seen coming.
      const breath = 0.85 + 0.15 * sin(time * 2 + i);
      this.prop(light, 'glow', x, cy, 130 * zoom, 130 * zoom, [0.86, 0.90, 1, 0.34 * seen * breath]);
    }
    this.prop(solid, lit ? 'lantern_on' : 'lantern_off', x, cy, w, h, fade(WHITE, seen));
  }

  arches() {
    const { s, frame } = this, { run } = s;
    for (let i = max(0, run.nextIndex - 16); i < min(run.platforms.length, run.nextIndex + 17); i++) {
      const p = run.platforms[i];
      if (p.gateTo === 0) continue;
      const [x, y] = s.project(p.x, p.z), k = ARCH_SCALE * p.r * s.zoom;
      // A gate passed stays, with its lantern, until it leaves the screen.
      const seen = clamp(1 - (p.z - run.pz - 13.5) / 2.5, 0, 1) * this.skyBand(y - 300 * k);
      if (seen < 0.02) continue;
      const light = max(this.lightAt(p.x, p.z), 0.35), numberY = y - 196 * k;
      this.sprite(frame.back.solid, TEX.ARCH + run.gate % 4, x, y - 88 * k, 880 * k, 720 * k, [light, light, light, seen]);
      this.text(frame.back, p.gateTo + 1, 20, x, numberY - 12, fade(CREAM, seen));
      // A gate is a lantern too. It hangs under the number.
      this.lantern(i, x, y, seen, numberY + 12);
    }
  }

  tethers() {
    const { run, holds } = this.s, live = new Map();
    for (let i = max(0, run.nextIndex - 8); i < min(run.platforms.length - 2, run.nextIndex + 19); i++) {
      const p = run.platforms[i];
      if (p.lineId === 0 || p.lineAt !== 0) continue;
      const slots = run.platforms.slice(i, i + 3);
      const seen = slots.reduce((sum, q) => sum + this.distanceFade(q.z - run.pz), 0) / 3;
      if (seen < 0.05) continue;
      const hold = holds.find(h => h.id === p.lineId);
      const key = [seen * 40, (hold?.from ?? 0) * 50, (hold?.to ?? 0) * 50].map(Math.round).join();
      let mesh = this.meshes.get(p.x + p.z * 1e4);
      if (mesh?.key !== key) mesh = { key, verts: tether(slots, seen, hold && [hold.from, hold.to]) };
      live.set(p.x + p.z * 1e4, mesh);
      this.frame.addPlane(mesh.verts);
    }
    this.meshes = live;
  }

  // -------------------------------------------------------------- the spark and effects

  trail() {
    const { s } = this;
    if (s.trailA < 0.02 || s.trail.length < 2) return;
    const points = s.trail.map(([x, z]) => s.project(x, z));
    if (s.phase !== 'dying') points.push(this.sparkAt);
    this.ribbon(points, 16 * s.zoom, [1, 0.55, 0.22, 0.35 * s.trailA]);
    this.ribbon(points, 3.4 * s.zoom, [1, 0.92, 0.75, 0.9 * s.trailA]);
  }

  ribbon(points, width, color) {
    for (let i = 1; i < points.length; i++) {
      const [ax, ay] = points[i - 1], [bx, by] = points[i];
      const len = Math.hypot(bx - ax, by - ay);
      if (len >= 0.5) this.prop(this.frame.back.light, 'white', (ax + bx) / 2, (ay + by) / 2, len, width, color, Math.atan2(by - ay, bx - ax));
    }
  }

  spark() {
    const { s } = this, { solid, light } = this.frame.front, { zoom, stretch, time } = s;
    let [x, y] = this.sparkAt, seen = 1;
    if (s.phase === 'dying') {
      y += s.dyingT ** 2 * 400;
      seen = clamp(1 - max(0, s.dyingT - 0.08) / 0.55, 0, 1);
    } else {
      y += (sin(time * 5) * 3 - 14 - s.run.hopLift * 52) * zoom;
    }
    // Its glow is a little smaller in the dark, so it does not light the stones.
    const glow = s.dark ? 0.6 + 0.4 * s.env : 1;
    const g = 256 * 0.62 * zoom * (1 + stretch), side = 256 * 0.27 * zoom * seen;
    this.prop(light, 'glow', x, y + 2, g, g, [1, 0.52, 0.2, 0.72 * seen * glow]);
    this.prop(solid, 'spark', x, y, side * (1 + stretch), side * (1 - stretch * 0.65), fade(WHITE, seen), sin(time * 1.4) * 0.08);
  }

  effects() {
    const { s, frame } = this, { solid, light } = frame.front;
    for (const b of s.bits) {
      const u = clamp(b.life / b.max, 0, 1), side = b.size * u * 64;
      this.prop(light, 'mote', b.x, b.y, side, side, fade(b.color, u));
    }
    for (const { at, life, color } of s.waves) {
      const u = clamp(life / WAVE_TIME, 0, 1), side = (1.15 - 0.97 * u) * s.zoom * 256;
      this.prop(light, 'ring', ...at, side, side, fade(color, u));
    }
    for (const f of s.floaters) this.text(frame.front, f.text, f.size, f.x, f.y, fade(f.color, clamp(f.life / f.max, 0, 1)));
    const mix = (a, b, t) => a + (b - a) * t;
    for (const { from, amount, t } of s.flies) {
      const e = smooth(0, 1, t);
      this.label(`+${amount}`, 32, mix(from[0], this.w * 0.5, e), mix(from[1], s.view.top + 40, e) - 16, fade(GOLD, min(1, (1 - t) / 0.15)), 0.5, 1.2 - 0.2 * e);
    }
    for (const { from, color, t } of s.catches) {
      const e = smooth(0, 1, t), [x, y] = this.socketAt(color), side = 192 * mix(0.36, 0.15, e) * s.zoom;
      this.prop(solid, 'gem', mix(from[0], x, e), mix(from[1], y, e), side, side, fade(GEMS[color], min(1, (1 - t) / 0.14)));
    }
  }

  // -------------------------------------------------------------- the HUD and the menus

  hud() {
    const { s } = this;
    if (s.phase === 'title') this.title();
    else if (s.phase === 'scores') this.highScores();
    else if (s.phase === 'over') this.result();
    else if (s.onCard) this.card();
    else this.playing();
    if (s.flash > 0.01) this.box(-2, -2, this.w + 4, this.h + 4, [1, 0.96, 0.92, s.flash], 0);
  }

  playing() {
    const { s, w, h } = this, { run, best, drilling } = s, { top, bottom } = s.view;
    const flying = s.flies.reduce((sum, f) => sum + f.amount, 0);
    const shown = s.phase === 'dying' ? s.final.score : run.score - flying;
    const ahead = best > 0 && run.score > best && s.phase === 'play';
    this.label(shown, 64, w * 0.5, top + 8, ahead ? GOLD : CREAM, 0.5, s.punch);
    const showBest = best > 0 && !drilling;
    if (!drilling) this.label(`GATE  ${run.gate + 1}`, 20, w * 0.5, top + 78, this.act.edge);
    if (showBest) this.label(`BEST  ${best}`, 16, w * 0.5, top + 108, fade(CREAM, 0.7));
    this.bonus(w * 0.5, top + (showBest ? 132 : 108));
    this.sockets();
    if (!drilling) this.button('pause', 'II', w - 64, top + 8, 48, 36);
    this.coach();
    if (s.phase === 'play') this.bonusTag();
    if (s.phase === 'paused') {
      this.shade(0.28);
      this.label('Paused', 48, w * 0.5, h * 0.40, CREAM);
      this.label('Tap to continue', 20, w * 0.5, h * 0.40 + 58, fade(CREAM, 0.8));
    }
    if (drilling) {
      this.button('menu', 'Menu', 16, top + 8, 96, 40);
      const hint = run.drillPassed ? 'Nice!' : s.drillRetry > 0 ? 'Try again.' : PRACTICE[s.drill];
      this.block(hint, 20, 24, h - bottom - 80, w - 48, CREAM);
    }
  }

  title() {
    const { s, w, h } = this, y = h * 0.09;
    this.label('HIBANA', 48, w * 0.5, y, CREAM);
    this.prop(this.frame.hud.solid, 'kanji', w * 0.5, y + 100, 132, 68, WHITE);
    this.label('Tap to veer', 20, w * 0.5, y + 150, fade(CREAM, 0.775 + 0.225 * sin(s.time * 2.4)));
    const bw = min(280, w - 64), x = (w - bw) * 0.5, by = h - s.view.bottom - 184;
    if (s.best > 0) this.label(`BEST  ${s.best}`, 16, w * 0.5, by - 36, GOLD);
    this.button('start', 'Start', x, by, bw, 52, true);
    this.button('how', 'How to play', x, by + 66, bw, 52);
    this.button('scores', 'Scores', x, by + 132, bw, 52);
  }

  card() {
    const { s, w, h } = this, { top, bottom } = s.view;
    const { title, text, button } = LESSONS[s.lesson];
    // The card's scene shows through, with its hints.
    this.shade(0.25);
    this.coach();
    // A long title steps down a size to fit the screen.
    const size = [32, 26].find(n => this.type.measure(title, n) <= w - 40) ?? 22;
    this.label(title, size, w * 0.5, top + 16, CREAM);
    const used = this.block(text, 20, 32, top + 72, w - 64, fade(CREAM, 0.92));
    // The Points and bonus card shows the score and bonus as they look in play.
    if (s.subject === 'start') {
      const y = top + 72 + used + 36;
      this.label(s.run.score, 64, w * 0.5, y, CREAM);
      this.bonus(w * 0.5, y + 74);
    }
    const bw = min(240, w - 80), x = (w - bw) * 0.5, y = h - bottom - 108;
    this.button('next', button, x, y, bw, 52, true);
    this.button('back', 'Back', x, y + 58, bw, 44);
  }

  highScores() {
    const { s, w, h } = this, { top, bottom } = s.view, tab = s.scoresTab;
    this.shade(0.42);
    this.label('High Scores', 32, w * 0.5, top + 16, CREAM);
    const tw = min(110, (w - 48) / 3), tx = (w - tw * 3 - 16) * 0.5;
    TABS.forEach((id, k) => this.button(id, id[0].toUpperCase() + id.slice(1), tx + k * (tw + 8), top + 62, tw, 40, id === tab));
    if (s.scores.length === 0) this.label('No runs yet', 20, w * 0.5, top + 130, fade(CREAM, 0.7));
    const faint = fade(CREAM, 0.6);
    // Each run: the list's value and the name, then the other two values.
    ranked(s.scores, tab).forEach((e, i) => {
      const y = top + 120 + i * 46;
      const says = { score: `${e.score}`, combo: `×${e.combo}`, gate: `Gate ${e.gate}` };
      this.label(says[tab], 20, 32, y, GOLD, 0);
      this.label(e.name, 20, 118, y, CREAM, 0);
      this.label(day(e.at), 16, w - 32, y + 3, faint, 1);
      this.label(TABS.filter(t => t !== tab).map(t => says[t]).join('  ·  '), 16, 118, y + 24, faint, 0);
    });
    const bw = min(240, w - 80);
    this.button('back', 'Back', (w - bw) * 0.5, h - bottom - 64, bw, 48);
  }

  result() {
    const { s, w, h } = this, { top, bottom } = s.view, { final } = s;
    this.shade(0.38);
    const bw = min(280, w - 64), x = (w - bw) * 0.5, by = h - bottom - 118;
    const y = top + (by - top) * 0.34;
    this.label(final.reason, 26, w * 0.5, y, ROSE);
    if (final.newScore) this.label('NEW BEST', 20, w * 0.5, y + 34, GOLD);
    this.label(final.score, 64, w * 0.5, y + 70, CREAM);
    // The run's best combo and the gate it reached, gold when a record.
    for (const [cx, value, name, isRecord] of [[0.32, `×${final.combo}`, 'BEST COMBO', final.newCombo], [0.68, final.gate, 'GATE', final.newGate]]) {
      this.label(value, 32, w * cx, y + 148, isRecord ? GOLD : CREAM);
      this.label(name, 16, w * cx, y + 190, fade(CREAM, 0.65));
    }
    this.button('start', 'Retry', x, by, bw, 52, true);
    this.button('home', 'Home', x, by + 66, bw, 52);
  }

  /** The bonus still to bank, and the multiplier the next lantern banks it at. */
  bonus(cx, y) {
    const { type } = this, gap = 10, label = 'BONUS';
    const { amount, mult, color } = this.bonusText(0.8);
    const wl = type.measure(label, 16), wa = type.measure(amount, 22), wm = type.measure(mult, 22);
    const x = cx - (wl + wa + wm + gap * 2) * 0.5;
    this.label(label, 16, x, y + 4, fade(CREAM, 0.7), 0);
    this.label(amount, 22, x + wl + gap, y, CREAM, 0);
    this.label(mult, 22, x + wl + wa + gap * 2, y, color, 0);
  }

  bonusText(a) {
    const { bonus, combo } = this.s.run;
    return { amount: `+${bonus}`, mult: `×${combo}`, color: combo > 0 ? GOLD : fade(ROSE, a) };
  }

  /**
   * The bonus and multiplier, live, over the next lantern, where they will be
   * banked. While that lantern is still beyond the top of the track, the tag
   * waits at the top, above where it will appear.
   */
  bonusTag() {
    const { s, w, type } = this, { run, zoom } = s;
    const p = run.platforms.slice(run.nextIndex).find(q => q.lantern);
    if (!p) return;
    const [x, stoneY] = s.project(p.x, p.z);
    // Over the gate's arch, or over the lantern hanging above its stone.
    const above = p.gateTo > 0 ? 448 * ARCH_SCALE * p.r : LANTERN_LIFT + (LANTERN_FOOT + 64) * LANTERN_SCALE;
    const y = max(stoneY - above * zoom - 22, s.view.top + 200);
    const { amount, mult, color } = this.bonusText(0.85);
    const wa = type.measure(amount, 22), width = wa + 8 + type.measure(mult, 22) + 20;
    const left = clamp(x - width * 0.5, 8, w - width - 8);
    this.box(left, y - 16, width, 32, [0.03, 0.04, 0.07, 0.55], 10);
    this.label(amount, 22, left + 10, y - 14, CREAM, 0);
    this.label(mult, 22, left + 10 + wa + 8, y - 14, color, 0);
  }

  socketAt(i) {
    const step = SOCKET + SOCKET_GAP;
    return [this.w * 0.5 + (i - 3) * step, this.s.view.top + SOCKET_TOP + SOCKET * 0.5];
  }

  sockets() {
    const { solid } = this.frame.hud;
    this.s.run.gems.forEach((lit, i) => {
      const at = this.socketAt(i);
      this.prop(solid, 'ring', ...at, SOCKET, SOCKET, fade(GEMS[i], lit ? 0.9 : 0.32));
      if (lit) this.prop(solid, 'gem', ...at, SOCKET * 0.72, SOCKET * 0.72, GEMS[i]);
    });
  }

  /**
   * Hints on the track, every run: the Perfect zone and TAP on the first two
   * bends, JUMP on the first Rift, and HOLD and RELEASE on the first Tether.
   * Practice runs and cards show the hint for their own move.
   */
  coach() {
    const { s } = this, { run } = s, { platforms, pz, nextIndex } = run;
    const hints = [];
    const opens = p => p.lineId !== 0 && p.lineAt === 0;
    let line = null; // the Tether being taught
    if (s.phase === 'play') {
      const near = p => p && p.z - pz <= 9;
      const bend = platforms.filter(p => p.corner).slice(0, 2).find(p => p.z + p.r * 0.72 >= pz);
      const rift = platforms.find(p => p.bomb);
      line = platforms.find(opens);
      if (near(bend)) hints.push([bend, 'TAP']);
      if (near(rift) && rift.i >= nextIndex) hints.push([rift, 'JUMP']);
      if (near(line) && line.i >= nextIndex) hints.push([line, 'HOLD']);
    } else if (s.onCard || (s.drilling && !run.drillPassed)) {
      const [is, word] = { turn: [p => p.corner, 'TAP'], bomb: [p => p.bomb, 'JUMP'], line: [opens, 'HOLD'] }[s.subject] ?? [];
      const p = is && platforms.slice(max(0, nextIndex - 1)).find(is);
      if (p) hints.push([p, word]);
      if (word === 'HOLD') line = p;
    }
    // RELEASE on the Tether's last stone, while it is ahead.
    const end = line && platforms[line.i + 2];
    if (end && end.z - pz >= -0.2 && end.z - pz <= 11) hints.push([end, 'RELEASE']);

    const pulse = 0.5 + 0.5 * sin(s.time * 4.4);
    for (const [p, word] of hints) {
      // The Perfect zone, flat on the stone: turn with the spark over it.
      if (word === 'TAP') this.frame.addPlane(zone(p.x, p.z, PERFECT_DIST, this.distanceFade(p.z - pz), pulse));
      const [x, y] = s.project(p.x, p.z), half = this.type.measure(word, 20) * 0.5 + 4;
      this.text(this.frame.front, word, 20, clamp(x, half + 8, this.w - half - 8), y - 92 * s.zoom, fade(GOLD, 0.45 + pulse * 0.55));
    }
  }
}

/** Splits text into lines no wider than `width`. */
export function wrap(type, text, size, width) {
  const lines = [];
  for (const paragraph of text.split('\n')) {
    let line = '';
    for (const word of paragraph.split(' ')) {
      const longer = line ? `${line} ${word}` : word;
      if (line && type.measure(longer, size) > width) {
        lines.push(line);
        line = word;
      } else {
        line = longer;
      }
    }
    lines.push(line);
  }
  return lines;
}

const day = at => new Date(at * 1000).toLocaleDateString('en-US', { month: 'short', day: 'numeric' });
