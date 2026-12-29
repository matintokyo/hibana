// The game around a run: its screens, the camera, the effects, How to play,
// and saves. The rules are in sim.js, and painter.js draws what is here.

import { Run, SUBSTEP, GEM_SCORE, SET_SCORE, DEATH } from './sim.js';
import { load, store, cleanName, keepers, record } from './save.js';
import { LESSONS } from './lessons.js';
import { GOLD, ROSE, GLOW, FIRE, GEMS, actOf } from './colors.js';

/** A stone's spacing on screen, in pixels, before zoom. */
export const PIX_X = 64, PIX_Z = 40;
/** Seconds a shock wave spreads. */
export const WAVE_TIME = 0.36;

/**
 * Light, in stones from the last lantern. The whole scene is lit to
 * LANTERN_FULL, then darkens until LANTERN_REACH, so the stretch before the
 * next lantern is dark.
 */
const LANTERN_FULL = 5, LANTERN_REACH = 13;
/** How far ahead, in seconds, beats are scheduled before the spark reaches them. */
const BEAT_AHEAD = 0.12;
/** Seconds a banked bonus takes to fly from its lantern into the score. */
const FLY_TIME = 0.6;
/** Seconds a gem takes to fly to its socket. */
const CATCH_TIME = 0.46;
/** Two turns closer together than this count as one press. */
const FLIP_LOCK = 0.055;

export const clamp = (v, lo, hi) => Math.min(hi, Math.max(lo, v));
export function smooth(e0, e1, x) {
  const t = clamp((x - e0) / (e1 - e0), 0, 1);
  return t * t * (3 - 2 * t);
}
/** The share of the way to a target to move in `dt` seconds, so easing looks the same at any frame rate. */
const ease = (rate, dt) => 1 - Math.exp(-rate * dt);

export class Session {
  /** `askName(prefill)` shows the name box. Its answer goes to `nameRun`. */
  constructor(askName = () => {}) {
    this.askName = askName;
    const { scores, lastName } = load();
    this.scores = scores;
    this.lastName = lastName;
    this.naming = null; // the run waiting for its name
    this.scoresTab = 'score';

    this.run = new Run(1);
    this.phase = 'title'; // title, tutorial, scores, play, paused, dying, over
    this.time = 0;
    this.cues = []; // sounds to play
    this.buttons = []; // where the buttons were last drawn
    this.view = { w: 402, h: 874, top: 0, bottom: 0 };

    this.lesson = 0;
    this.drill = ''; // the practice being played, or empty on a card
    this.cardFocus = null; // what a card's camera frames with the spark
    this.drillWait = 0;
    this.drillRetry = 0;
    this.dyingT = 0;
    this.final = null; // the last run's result

    this.anchorY = 0.64;
    this.trauma = 0;
    this.shake = [0, 0];
    this.flash = 0;
    this.punch = 1;
    this.stretch = 0;
    this.flipLock = 0;
    this.trail = [];
    this.trailClock = 0;
    this.trailA = 0;
    this.clearFx();
    this.snap();
  }

  get drilling() { return this.phase === 'tutorial' && this.drill !== ''; }
  get onCard() { return this.phase === 'tutorial' && this.drill === ''; }
  /** What the card on show, or the practice being played, is about. */
  get subject() { return this.drill || LESSONS[this.lesson].scene; }
  get moving() { return this.phase === 'play' || this.drilling; }
  /** Whether the run is lit by lanterns. Menus and practice stay fully lit. */
  get dark() { return ['play', 'paused', 'dying'].includes(this.phase); }
  get best() { return record(this.scores, 'score'); }

  cue(type, more) { this.cues.push({ type, ...more }); }

  // -------------------------------------------------------------- each frame

  /**
   * Moves everything on by `dt` seconds. The input says what happened since
   * the last frame: `down`, `up`, `escape`, `hidden`, the pointer's `pos`, and
   * `downAgo`, how many seconds before this frame the press came. Returns the
   * sounds to play.
   */
  update(dt, input) {
    this.time += dt;
    this.flipLock = Math.max(0, this.flipLock - dt);
    this.moveAnchor(dt);
    this.trauma = Math.max(0, this.trauma - dt * 1.65);
    const mag = this.trauma * this.trauma * 18;
    this.shake = [(Math.random() * 2 - 1) * mag, (Math.random() * 2 - 1) * mag];

    if (input.hidden && this.phase === 'play') this.pause();
    if (input.escape) this.onEscape();

    // A press counts at the moment it came, not at the start of the frame:
    // move the run up to that moment, let the press act, then play the rest.
    let left = this.moving && !input.hidden ? dt : 0;
    if (input.down) {
      if (left > 0 && !this.hit(input.pos)) {
        const before = clamp(dt - input.downAgo, 0, dt);
        this.play(before);
        left = dt - before;
      }
      this.onPress(input.pos);
    }
    if (input.up && this.moving) this.run.setHolding(false);
    if (input.bot && this.phase === 'title' && this.time > 0.4) this.startRun();

    if (this.moving && !input.hidden) {
      this.play(left, input.bot);
      this.trackHolds();
      this.trace(dt);
      this.scheduleBeats();
      if (this.drilling) this.advanceDrill(dt);
    } else if (this.phase === 'dying') {
      this.dyingT += dt;
      if (this.dyingT >= 0.70) this.reveal();
    }
    if (this.phase !== 'dying') this.follow(dt);
    this.decay(dt);
    return this.cues.splice(0);
  }

  /** Plays the run on by `dt` seconds. */
  play(dt, bot) {
    if (bot && this.phase === 'play') {
      for (let left = dt; left > 0; left -= SUBSTEP) {
        const h = Math.min(left, SUBSTEP);
        this.run.botTick(h);
        this.consume(this.run.step(h));
      }
    } else {
      this.consume(this.run.step(dt));
    }
  }

  // -------------------------------------------------------------- input

  onEscape() {
    if (this.phase === 'tutorial' || this.phase === 'scores') this.showTitle();
    else if (this.phase === 'play') this.pause();
    else if (this.phase === 'paused') this.resume();
  }

  onPress(pos) {
    const id = this.hit(pos);
    // Every button clicks, except those that start the music: Start, Retry,
    // and a card's button into its practice open on the run's own beat.
    const starts = id === 'start' || (id === 'next' && this.onCard && LESSONS[this.lesson].practice);
    if (id && !starts) this.cue('button');
    switch (this.phase) {
      case 'title':
        if (id === 'start') this.startRun();
        if (id === 'how') this.showCard(0);
        if (id === 'scores') {
          this.phase = 'scores';
          this.scoresTab = 'score';
        }
        break;
      case 'scores':
        if (id === 'back') this.showTitle();
        else if (id) this.scoresTab = id;
        break;
      case 'tutorial':
        if (this.drill) {
          if (id === 'menu') this.showTitle();
          else this.act();
        } else if (id === 'back') {
          if (this.lesson > 0) this.showCard(this.lesson - 1);
          else this.showTitle();
        } else {
          this.nextCard();
        }
        break;
      case 'play':
        if (id === 'pause') this.pause();
        else this.act();
        break;
      case 'paused':
        this.resume();
        break;
      case 'over':
        if (id === 'start') this.startRun();
        if (id === 'home') this.showTitle();
        break;
    }
  }

  /** The button at a point, if any. */
  hit([x, y]) {
    return this.buttons.findLast(b => x >= b.x && x <= b.x + b.w && y >= b.y && y <= b.y + b.h)?.id;
  }

  /** A press in a run. */
  act() {
    this.run.setHolding(true);
    const action = this.run.press();
    if (action === 'flip') {
      if (this.flipLock > 0) {
        this.run.cancelFlip();
        return;
      }
      this.flipLock = FLIP_LOCK;
      this.cue('tap');
      this.stretch = Math.max(this.stretch, 0.1);
    } else if (action === 'hop') {
      this.stretch = Math.max(this.stretch, 0.18);
    } else if (action === 'line') {
      this.stretch = Math.max(this.stretch, 0.08);
      this.cue('lineBegin');
    }
  }

  // -------------------------------------------------------------- screens

  /** Puts a new run on the track, with nothing left over from the last. */
  setRun(run) {
    this.run = run;
    this.clearFx();
    this.snap();
  }

  startRun() {
    this.drill = '';
    this.phase = 'play';
    this.flash = Math.max(this.flash, 0.12);
    this.setRun(new Run(Date.now()));
    this.cue('begin');
  }

  pause() {
    this.phase = 'paused';
    this.cue('pause');
  }

  resume() {
    this.phase = 'play';
    this.cue('begin');
    // Beats scheduled before the pause were cut; schedule them again.
    this.beatNext = 0;
  }

  showTitle() {
    // A practice run or a card's scene leaves its own track behind, so the
    // title gets a fresh one.
    const fresh = this.phase === 'tutorial';
    this.phase = 'title';
    this.drill = '';
    this.lesson = 0;
    this.cardFocus = null;
    if (fresh) this.setRun(new Run(Date.now()));
    this.cue('title');
  }

  /** The card's button: its practice if it has one, else the next card, or the title after the last. */
  nextCard() {
    if (LESSONS[this.lesson].practice) this.beginDrill(LESSONS[this.lesson].scene);
    else if (this.lesson + 1 < LESSONS.length) this.showCard(this.lesson + 1);
    else this.showTitle();
  }

  beginDrill(kind) {
    this.drill = kind;
    this.drillWait = 0;
    this.drillRetry = 0;
    this.setRun(new Run(1, kind));
    this.cue('begin');
  }

  failDrill() {
    this.cue('die');
    this.beginDrill(this.drill);
    this.drillRetry = 1.6;
    this.trauma = 0.35;
    this.flash = Math.max(this.flash, 0.28);
  }

  advanceDrill(dt) {
    this.drillRetry = Math.max(0, this.drillRetry - dt);
    if (!this.run.drillPassed) return;
    this.drillWait += dt;
    if (this.drillWait >= 0.65) this.showCard(this.lesson + 1);
  }

  /**
   * Shows a How to play card. Behind it is a still scene: a run stopped with
   * what the card explains just ahead of the spark.
   */
  showCard(lesson) {
    this.phase = 'tutorial';
    this.drill = '';
    this.lesson = lesson;
    const { scene, practice } = LESSONS[lesson];
    const run = practice ? new Run(1, scene) : new Run(7);
    const isSubject = {
      turn: p => p.corner,
      bomb: p => p.bomb,
      line: p => p.lineId !== 0 && p.lineAt === 0,
      lantern: p => p.lantern,
      gem: p => p.gem >= 0,
    }[scene];
    const ahead = () => {
      for (const p of run.stones(run.nextIndex, run.nextIndex + 5)) {
        if (isSubject(p) && p.z - run.pz >= 1.6 && p.z - run.pz <= 3.2) return p;
      }
      return null;
    };
    // Play on with the bot until the scene is ready.
    let focus = null, perfect = null;
    for (let guard = 0; run.alive && guard < 40000; guard++) {
      if (scene === 'start' && run.pz >= 7) focus = run.platforms[1]; // the first stone that scores
      if (isSubject) focus = ahead();
      if (focus) break;
      run.botTick(SUBSTEP);
      const events = run.step(SUBSTEP);
      if (scene === 'perfect') focus = perfect = events.find(e => e.type === 'perfect' && e.combo >= 2);
    }
    this.cardFocus = focus && [focus.x, focus.z];
    this.setRun(run);
    // The Perfect Combo card shows the moment a Perfect lands.
    if (perfect) this.showPerfect(perfect, 60, 0.2);
  }

  // -------------------------------------------------------------- what happened in the run

  consume(events) {
    for (const e of events) {
      const at = this.project(e.x ?? 0, e.z ?? 0);
      switch (e.type) {
        case 'land':
          this.ignite.set(e.index, 1);
          this.stretch = Math.max(this.stretch, 0.12);
          this.punch = Math.max(this.punch, 1.06);
          break;
        case 'perfect':
          this.cue('perfect', { combo: e.combo });
          this.punch = Math.max(this.punch, 1.18);
          this.trauma = Math.max(this.trauma, 0.16);
          this.flash = Math.max(this.flash, 0.06);
          this.showPerfect(e, 110, WAVE_TIME);
          break;
        case 'near':
          this.trauma = Math.max(this.trauma, 0.34);
          this.float('CLOSE', at, 28, ROSE, 22);
          break;
        case 'break': // the multiplier is lost where the player is looking
          this.float('×0', at, 58, ROSE, 26);
          break;
        case 'gem':
          this.cue('gem');
          this.punch = Math.max(this.punch, 1.12);
          this.float(`+${GEM_SCORE}`, at, 42, GEMS[e.color], 22);
          this.burst(at, 7, GEMS[e.color], 90);
          if (e.fresh) this.catches.push({ from: at, color: e.color, t: 0 });
          if (e.set) {
            this.cue('gemSet');
            this.punch = Math.max(this.punch, 1.28);
            this.flash = Math.max(this.flash, 0.22);
            this.trauma = Math.max(this.trauma, 0.2);
            this.float(`+${SET_SCORE}`, at, 78, GOLD, 32);
          }
          break;
        case 'hop':
          this.cue('hop');
          break;
        case 'line':
          this.cue('lineClear');
          this.punch = Math.max(this.punch, 1.08);
          break;
        case 'bank': {
          const gained = e.bonus * e.mult;
          this.cue('bank', { gained });
          this.lightZ = e.z;
          if (gained > 0) {
            // The bonus flies up from the lantern into the score.
            this.flies.push({ from: [at[0], at[1] - 76], amount: gained, t: 0 });
            this.burst(at, 12, GLOW, 140);
          } else {
            this.float('×0', at, 76, ROSE, 26);
          }
          this.waves.push({ at, life: WAVE_TIME, color: GLOW });
          break;
        }
        case 'gate':
          this.cue('gate');
          this.flash = Math.max(this.flash, 0.14);
          this.punch = Math.max(this.punch, 1.1);
          this.float(`GATE ${e.gate}`, at, 120, actOf(this.run.gate).edge, 26);
          break;
        case 'die':
          if (this.drilling) this.failDrill();
          else this.fall(e.reason);
          break;
      }
    }
  }

  showPerfect({ combo, x, z }, speed, life) {
    const at = this.project(x, z);
    this.float(`PERFECT  ×${combo}`, at, 34, GOLD, 26);
    this.burst(at, 8, GOLD, speed);
    this.waves.push({ at, life, color: GOLD });
  }

  fall(reason) {
    const { run } = this;
    this.phase = 'dying';
    this.dyingT = 0;
    this.final = { reason: DEATH[reason], score: run.score, combo: run.maxCombo, gate: run.gate + 1 };
    this.trauma = 0.92;
    this.flash = 0.62;
    this.burst(this.project(run.px, run.pz), 26, FIRE, 220);
    this.cue('die');
  }

  /** The result screen, once the spark has fallen. */
  reveal() {
    const { final } = this, earlier = this.scores;
    const beats = tab => final.score > 0 && final[tab] > record(earlier, tab);
    final.newScore = beats('score');
    final.newCombo = beats('combo');
    final.newGate = beats('gate') && earlier.length > 0;
    if (final.score > 0) {
      const entry = { score: final.score, combo: final.combo, gate: final.gate, at: Math.floor(Date.now() / 1000), name: this.lastName || 'Player' };
      this.scores = keepers([...earlier, entry]);
      if (this.scores.includes(entry)) { // it made a top ten
        this.naming = entry;
        this.askName(this.lastName);
      }
      this.save();
    }
    if (final.newScore) this.cue('fanfare');
    this.setRun(new Run(Date.now()));
    this.anchorY = 0.46;
    this.phase = 'over';
    this.flash = Math.max(this.flash, 0.22);
  }

  /** The name box's answer. */
  nameRun(raw) {
    if (!this.naming) return;
    this.lastName = this.naming.name = cleanName(raw);
    this.naming = null;
    this.cue('button');
    this.save();
  }

  save() { store(this); }

  // -------------------------------------------------------------- effects

  clearFx() {
    this.ignite = new Map(); // stones just crossed, and how hot they still are
    this.bits = [];
    this.waves = [];
    this.floaters = [];
    this.trail = [];
    this.catches = []; // gems flying to their sockets
    this.flies = []; // bonuses flying into the score, which waits for them to land
    this.holds = []; // the stretch of each Tether that was held
    this.beatNext = 0; // the next stone whose beat is not yet scheduled
    this.lightZ = 0; // the last lantern lit
    this.env = 1; // the light over the whole scene, 1 at full
  }

  float(text, at, up, color, size) {
    this.floaters.push({ text, x: at[0], y: at[1] - up, life: 0.72, max: 0.72, color, size });
  }

  burst(at, count, color, speed) {
    const { random } = Math;
    for (let i = 0; i < count; i++) {
      const angle = random() * Math.PI * 2, v = speed * (0.25 + random() * 0.75);
      this.bits.push({
        x: at[0], y: at[1], vx: Math.cos(angle) * v, vy: Math.sin(angle) * v,
        life: 0.28 + random() * 0.34, max: 0.62, size: 0.12 + random() * 0.22, color, gravity: 20 + random() * 240,
      });
    }
  }

  decay(dt) {
    this.punch += (1 - this.punch) * ease(12, dt);
    this.stretch -= this.stretch * ease(9, dt);
    this.flash = Math.max(0, this.flash - dt * 2.4);
    for (const [i, heat] of this.ignite) {
      if (heat > dt * 2.6) this.ignite.set(i, heat - dt * 2.6);
      else this.ignite.delete(i);
    }
    for (const b of this.bits) {
      b.life -= dt;
      b.vy += b.gravity * dt;
      b.x += b.vx * dt;
      b.y += b.vy * dt;
    }
    this.bits = this.bits.filter(b => b.life > 0);
    if (!this.onCard) { // a card holds its scene still, effects and all
      for (const w of this.waves) w.life -= dt;
      this.waves = this.waves.filter(w => w.life > 0);
      for (const f of this.floaters) {
        f.life -= dt;
        f.y -= 42 * dt;
      }
      this.floaters = this.floaters.filter(f => f.life > 0);
    }
    const light = this.dark ? 1 - smooth(LANTERN_FULL, LANTERN_REACH, this.run.pz - this.lightZ) : 1;
    this.env += (light - this.env) * ease(5, dt);
    for (const f of this.flies) f.t += dt / FLY_TIME;
    if (this.flies.some(f => f.t >= 1)) {
      this.flies = this.flies.filter(f => f.t < 1);
      this.punch = Math.max(this.punch, 1.35);
      this.flash = Math.max(this.flash, 0.08);
    }
    for (const c of this.catches) c.t += dt / CATCH_TIME;
    this.catches = this.catches.filter(c => c.t < 1);
    this.trailA = this.moving ? 1 : Math.max(0, this.trailA - dt * 1.6);
  }

  /**
   * Schedules the beat of each stone the spark is about to cross, timed to the
   * moment it crosses the stone's center. Speed is steady between gates, so
   * that moment is known a little ahead.
   */
  scheduleBeats() {
    const { run } = this;
    if (!run.alive) return;
    let i = Math.max(this.beatNext, run.nextIndex);
    for (; i < run.platforms.length; i++) {
      const p = run.platforms[i], delay = (p.z - run.pz) / run.speed;
      if (delay > BEAT_AHEAD) break;
      // A Rift has no beat: hopping it plays only the hop's own tone.
      if (!p.bomb) this.cue('stone', { index: i, gate: Math.max(p.gateTo, run.gate), delay: Math.max(0, delay) });
    }
    this.beatNext = i;
  }

  /** Leaves the trail behind the spark. */
  trace(dt) {
    this.trailClock += dt;
    if (this.trail.length && this.trailClock < 0.012) return;
    this.trailClock = 0;
    this.trail.push([this.run.px, this.run.pz]);
    if (this.trail.length > 20) this.trail.shift();
  }

  /** Follows each press on a Tether until it is let go. */
  trackHolds() {
    const { run } = this, holding = run.holding && run.alive;
    if (run.lineHold !== 0 && holding && !this.holds.some(h => h.id === run.lineHold)) {
      this.holds.push({ id: run.lineHold, from: run.pz, to: run.pz, live: true });
    }
    for (const hold of this.holds) {
      if (!hold.live) continue;
      hold.to = Math.max(hold.to, run.pz);
      hold.live = holding;
    }
  }

  // -------------------------------------------------------------- the camera

  /** Where a point on the track is on screen, in pixels. */
  project(x, z) {
    return [
      (x - this.camX) * PIX_X * this.zoom + this.view.w * 0.5 + this.shake[0],
      (this.camZ - z) * PIX_Z * this.zoom + this.view.h * this.anchorY + this.shake[1],
    ];
  }

  /** Where the camera aims: the spark, or on a card, halfway between the spark and what the card shows. */
  cameraTarget() {
    const x = this.run.px, z = this.run.pz + 0.25, f = this.cardFocus;
    return this.onCard && f ? [(x + f[0]) / 2, (z + f[1]) / 2] : [x, z];
  }

  snap() {
    [this.camX, this.camZ] = this.cameraTarget();
    this.zoom = this.zoomTarget();
  }

  follow(dt) {
    const [x, z] = this.cameraTarget(), zoom = this.zoomTarget();
    this.camX += (x - this.camX) * ease(9, dt);
    this.camZ += (z - this.camZ) * ease(7.5, dt);
    this.zoom += (zoom - this.zoom) * ease(zoom < this.zoom ? 2.4 : 0.7, dt);
  }

  /** Close in, but far enough out to fit the next stones across the screen. */
  zoomTarget() {
    const { run } = this;
    let far = 1.2;
    for (const p of run.stones(run.nextIndex - 1, run.nextIndex + 9)) far = Math.max(far, Math.abs(p.x - run.px));
    const fit = (this.view.w * 0.5 - 28) / (far * PIX_X + 80);
    return fit >= 0.71 ? 0.75 : Math.max(0.60, fit);
  }

  /** How far down the screen the spark sits. */
  moveAnchor(dt) {
    if (this.phase === 'dying') return;
    const target = this.onCard ? 0.70 : { title: 0.64, over: 0.46, scores: 0.46 }[this.phase] ?? 0.62;
    this.anchorY += (target - this.anchorY) * ease(5, dt);
  }
}
