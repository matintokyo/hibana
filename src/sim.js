// The track and its rules. The spark moves forward in z and sideways in x at
// the same rate. A tap flips the sign of x. Stones are diamonds. A centered
// flip at a bend stays on the stones. Nothing here draws or makes a sound.

import { clamp } from './math.js';

export const MAX_SPEED = 5.15;
export const BASE_SPEED = 2.22;
export const PRACTICE_SPEED = 1.55;
export const GATE_SPEEDS = [2.22, 2.71, 3.20, 3.69, 4.18, 4.66, 5.15];
export const GATE_BARS = [1, 2, 4, 6, 8, 12, 16];
export const PERFECT_DIST = 0.26;
export const NEAR_DIST = 0.52;
/** How far before or after a bend's center, in z, a turn still counts as that bend's. */
export const bendWindow = p => p.r * 0.72;
/** The longest stretch of time, in seconds, moved between two looks at the stones. */
export const SUBSTEP = 0.004;
/** A lantern stands on every bar line, so a lantern stretch is one bar. */
export const BAR = 16;
export const GEM_SCORE = 50;
export const SET_SCORE = 1000;
export const GEM_KINDS = 7;

const SUPPORT_EPS = 0.03;
const LOOKAHEAD = 16;
const FORK_LEN = 6;
const FORK_GAP = 32;
const FORK_FIRST = 20;

/** Why a run ended, as the result screen says it. */
export const DEATH = {
  early: 'Too soon',
  late: 'Too late',
  bomb: 'Into the Rift',
  line: 'Tether broke',
  edge: 'Off the edge',
};

const same = (a, b) => Math.abs(a - b) < 1e-4;
const isLantern = i => i > 0 && i % BAR === 0;
const radiusFor = i => 1.14 + (1.045 - 1.14) * clamp(i / 90, 0, 1);

function stone(i, x, z, lat, r) {
  return {
    i, x, z, r,
    lat, // which way the track runs onto the stone, and out of it
    exit: lat,
    corner: false, // a bend
    choice: false, // the stone a fork splits from
    lantern: false,
    gem: -1,
    bomb: false, // a Rift
    lineId: 0, // the Tether it belongs to, and which of its three stones it is
    lineAt: 0,
    gateTo: 0,
    turnFrom: 0, // a bend only for a spark coming this way, where a fork closes
    alt: null, // the other branch's stone, on a fork
  };
}

/** Random numbers from a seed: the same seed always lays the same track. */
class Rng {
  constructor(seed) { this.state = BigInt(seed) | 1n; }
  u32() {
    this.state = BigInt.asUintN(64, this.state + 0xA0761D6478BD642Fn);
    const t = this.state * (this.state ^ 0xE7037ED1A0B428DBn);
    return Number(BigInt.asUintN(32, (t >> 64n) ^ t));
  }
  int(lo, hi) { return hi <= lo ? lo : lo + this.u32() % (hi - lo + 1); }
  float() { return (this.u32() >>> 8) / 2 ** 24; }
  pick(options, weights) {
    const roll = this.int(1, weights.reduce((a, b) => a + b, 0));
    let sum = 0;
    return options.find((_, i) => (sum += weights[i]) >= roll);
  }
}

export class Run {
  /** `drill` is a practice track: 'turn', 'bomb' or 'line'. Empty is a real run. */
  constructor(seed, drill = '') {
    this.platforms = [];
    this.px = 0;
    this.pz = 0;
    this.lat = 1;
    this.speed = BASE_SPEED;
    this.gate = 0;
    this.alive = true;
    // 1 for each stone, straight away, plus each bonus banked at a lantern.
    this.score = 0;
    this.bonus = 0;
    this.combo = 0; // Perfects in a row, which is also the multiplier
    this.perfects = 0;
    this.maxCombo = 0;
    this.gems = Array(GEM_KINDS).fill(false);
    this.nextIndex = 1;
    this.practice = drill !== '';
    this.drillMark = -1;
    this.hopping = false;
    this.hopFromZ = 0;
    this.hopToZ = 0;
    this.hopBomb = -1;
    this.holding = false;
    this.lineHold = 0;
    this.lineEndZ = -1;

    // The last turn, until it is judged.
    this.flipX = 0;
    this.flipZ = 0;
    this.flipValid = false;
    this.brokeLine = false;
    // A bend whose center the spark has passed without turning yet. It stays
    // open until the end of its window; a turn in time is judged against it.
    this.openBend = null;
    this.judged = -1; // the last bend judged, so it is not judged twice
    this.queued = []; // events from a turn, handed on by the next step

    // The track being laid.
    this.rng = new Rng(seed);
    this.gx = 0;
    this.gz = 0;
    this.glat = 1;
    this.left = 0;
    this.leg = 0;
    this.legStart = 0;
    this.shortLegs = 0;
    this.forkAt = FORK_FIRST;
    this.lines = 1;
    this.gateAt = new Map();
    for (let g = 1; g < 65; g++) this.gateAt.set(Run.gateStone(g), g);

    this.botAim = null;
    if (this.practice) this.buildDrill(drill);
    else this.ensure(12);
  }

  static barsFor(gate) { return GATE_BARS[gate] ?? 16; }
  static speedFor(gate) { return GATE_SPEEDS[gate] ?? MAX_SPEED; }
  /** The stone gate `g` stands on. */
  static gateStone(g) {
    let i = 0;
    for (let k = 0; k < g; k++) i += Run.barsFor(k) * BAR;
    return i;
  }

  get drillPassed() { return this.practice && this.drillMark >= 0 && this.nextIndex > this.drillMark; }

  /** How high the spark is in a hop, from 0 to 1. */
  get hopLift() {
    if (!this.hopping || this.hopToZ <= this.hopFromZ) return 0;
    return Math.sin(Math.PI * clamp((this.pz - this.hopFromZ) / (this.hopToZ - this.hopFromZ), 0, 1));
  }

  // -------------------------------------------------------------- the player

  /** A press: hops a Rift, starts a Tether, or turns. Returns which it was. */
  press() {
    if (!this.alive || this.hopping) return 'none';
    this.ensure(this.pz + 8);
    if (this.tryHop()) return 'hop';
    if (this.tryLine()) return 'line';
    this.flip();
    return 'flip';
  }

  setHolding(down) {
    this.holding = down;
    if (down || !this.alive || this.lineHold === 0) return;
    if (this.pz < this.lineEndZ - 0.5) this.brokeLine = true;
  }

  flip() {
    if (!this.alive || this.hopping) return;
    this.lat = -this.lat;
    this.flipX = this.px;
    this.flipZ = this.pz;
    this.flipValid = true;
    this.judgeTurn();
  }

  cancelFlip() {
    this.lat = -this.lat;
    this.flipValid = false;
  }

  /**
   * Judges a turn the moment it happens, against the bend it belongs to: a
   * bend just passed and still open, or else the nearest bend ahead whose
   * window holds the turn. It must head out the bend's way.
   */
  judgeTurn() {
    let bend = null;
    if (this.openBend && this.turnFits(this.openBend)) {
      bend = this.openBend;
      this.openBend = null;
    } else {
      let nearest = Infinity;
      for (const p of this.stones(this.nextIndex, this.nextIndex + 3)) {
        if (!this.isBend(p) || p.i === this.judged || !this.turnFits(p)) continue;
        const d = Math.hypot(this.flipX - p.x, this.flipZ - p.z);
        if (d < nearest) { nearest = d; bend = p; }
      }
    }
    if (!bend) return;
    this.judged = bend.i;
    this.scoreBend(bend, this.queued);
  }

  /** Whether the last turn lies in a bend's window and heads out its way. */
  turnFits(p) { return this.turnedAt(p) && this.lat * p.exit > 0; }

  /** Whether the last turn lies in a bend's window, whichever way it heads. */
  turnedAt(p) { return this.flipValid && Math.abs(this.flipZ - p.z) <= bendWindow(p); }

  tryHop() {
    const bomb = this.bombWindow();
    if (!bomb || bomb.i + 1 >= this.platforms.length) return false;
    this.hopping = true;
    this.hopBomb = bomb.i;
    this.hopFromZ = this.pz;
    this.hopToZ = this.platforms[bomb.i + 1].z;
    return true;
  }

  tryLine() {
    const start = this.lineWindow();
    if (!start || start.i + 2 >= this.platforms.length) return false;
    this.lineHold = start.lineId;
    this.lineEndZ = this.platforms[start.i + 2].z;
    return true;
  }

  /** The Rift a press would hop right now, if any. */
  bombWindow() {
    const from = Math.max(0, Math.floor(this.pz) - 1);
    for (let j = from; j < Math.min(from + 6, this.platforms.length); j++) {
      const p = this.platforms[j];
      if (!p.bomb || p.i <= 0 || this.pz >= p.z - 0.02) continue;
      if (this.onStone(this.platforms[j - 1], this.px, this.pz)) return p;
    }
    return null;
  }

  /** The first stone of the Tether a press would start right now, if any. */
  lineWindow() {
    if (this.lineHold !== 0) return null;
    const from = Math.max(0, Math.floor(this.pz) - 1);
    for (let j = from; j < Math.min(from + 5, this.platforms.length); j++) {
      const p = this.platforms[j];
      if (p.lineId === 0 || p.lineAt !== 0 || this.nextIndex > p.i + 1) continue;
      if (this.onStone(p, this.px, this.pz)) return p;
    }
    return null;
  }

  // -------------------------------------------------------------- moving

  /** Moves the run on by `dt` seconds and returns what happened. */
  step(dt) {
    const events = this.queued;
    this.queued = [];
    for (let left = dt; left > 0 && this.alive; left -= SUBSTEP) this.move(Math.min(left, SUBSTEP), events);
    return events;
  }

  move(h, events) {
    if (this.brokeLine || (this.lineHold !== 0 && !this.holding && this.pz < this.lineEndZ - 0.5)) {
      this.die(events, 'line');
      return;
    }
    if (!this.practice) this.ensure(this.pz + LOOKAHEAD);
    this.speed = this.practice ? PRACTICE_SPEED : Run.speedFor(this.gate);
    this.px += this.lat * this.speed * h;
    this.pz += this.speed * h;
    if (!this.supported()) {
      this.die(events, this.classify());
      return;
    }
    while (this.nextIndex < this.platforms.length && this.platforms[this.nextIndex].z <= this.pz) {
      const p = this.stoneHere(this.nextIndex);
      if (!p) {
        this.die(events, this.classify());
        return;
      }
      if (p.bomb) {
        if (!this.hopping || this.hopBomb !== p.i) {
          this.die(events, 'bomb');
          return;
        }
        events.push({ type: 'hop' });
        this.nextIndex++;
        continue;
      }
      if (p.lineId !== 0 && p.lineAt > 0 && this.lineHold !== p.lineId) {
        this.die(events, 'line');
        return;
      }
      this.award(p, events);
      if (p.lineId !== 0 && p.lineAt === 2) {
        events.push({ type: 'line' });
        this.lineHold = 0;
      }
      this.nextIndex++;
    }
    // A bend passed without a turn closes at the end of its window. Missing a
    // fork's split is no miss: either branch is safe.
    const open = this.openBend;
    if (open && this.pz > open.z + bendWindow(open)) {
      this.openBend = null;
      this.judged = open.i;
      if (!open.choice) this.resetCombo(open, events);
    }
    if (this.hopping && this.pz >= this.hopToZ) this.hopping = false;
  }

  award(p, events) {
    events.push({ type: 'land', index: p.i });
    this.score += 1;
    this.bonus += 1;
    if (p.gem >= 0) {
      this.bonus += GEM_SCORE;
      const fresh = !this.gems[p.gem];
      this.gems[p.gem] = true;
      const set = this.gems.every(Boolean);
      if (set) {
        this.score += SET_SCORE;
        this.gems.fill(false);
      }
      events.push({ type: 'gem', x: p.x, z: p.z, color: p.gem, fresh, set });
    }
    // A bend is judged when its turn happens. Passing its center without a
    // turn leaves it open until the end of its window.
    if (this.isBend(p) && p.i !== this.judged) this.openBend = p;
    if (p.lantern) {
      this.score += this.bonus * this.combo;
      events.push({ type: 'bank', bonus: this.bonus, mult: this.combo, x: p.x, z: p.z });
      this.bonus = 0;
    }
    if (p.gateTo > this.gate) {
      this.gate = p.gateTo;
      this.speed = Run.speedFor(this.gate);
      events.push({ type: 'gate', gate: this.gate + 1, x: p.x, z: p.z });
    }
  }

  /** Scores a turn that fits bend `p`: a Perfect near its center, otherwise the multiplier is lost. */
  scoreBend(p, events) {
    const dist = Math.hypot(this.flipX - p.x, this.flipZ - p.z);
    this.flipValid = false;
    if (dist <= PERFECT_DIST) {
      this.combo++;
      this.maxCombo = Math.max(this.maxCombo, this.combo);
      this.perfects++;
      events.push({ type: 'perfect', combo: this.combo, x: p.x, z: p.z });
      return;
    }
    if (dist >= NEAR_DIST) events.push({ type: 'near', x: p.x, z: p.z });
    this.resetCombo(p, events);
  }

  resetCombo(p, events) {
    if (this.combo > 0) events.push({ type: 'break', x: p.x, z: p.z });
    this.combo = 0;
  }

  die(events, reason) {
    this.alive = false;
    events.push({ type: 'die', reason });
  }

  /** Why the spark is off the stones. */
  classify() {
    if (this.flipValid) {
      const { j, p } = this.nearestStone(this.flipX, this.flipZ);
      if (!this.countsAsCorner(p)) {
        const ahead = this.platforms.slice(j).find(q => q.corner);
        if (ahead && ahead.z - this.flipZ > 0.45) return 'early';
      } else if (this.flipZ > p.z + p.r * 0.40) {
        return 'late';
      } else if (this.flipZ < p.z - p.r * 0.48) {
        return 'early';
      }
    }
    const bend = this.cornerNear(this.pz);
    if (bend && this.lat * bend.exit < 0 && this.pz + 0.15 >= bend.z) return 'late';
    return 'edge';
  }

  // -------------------------------------------------------------- stones

  /** Every stone from index `from` up to `to`, both branches of a fork. */
  *stones(from, to) {
    for (let j = Math.max(0, from); j < Math.min(to, this.platforms.length); j++) {
      const p = this.platforms[j];
      yield p;
      if (p.alt) yield p.alt;
    }
  }

  indexAt(z) { return clamp(Math.round(z), 0, this.platforms.length - 1); }

  onStone(p, x, z) { return Math.abs(x - p.x) + Math.abs(z - p.z) <= p.r + SUPPORT_EPS; }

  supported() {
    const i = this.indexAt(this.pz);
    for (let j = Math.max(0, i - 3); j < Math.min(i + 4, this.platforms.length); j++) {
      const p = this.platforms[j];
      if (this.onStone(p, this.px, this.pz) || (p.alt && this.onStone(p.alt, this.px, this.pz))) return true;
    }
    return false;
  }

  /** The branch of stone `j` that the spark is on. */
  stoneHere(j) {
    let best = null, bestD = Infinity;
    for (const p of this.stones(j, j + 1)) {
      const d = Math.abs(this.px - p.x) + Math.abs(this.pz - p.z);
      if (d <= p.r + SUPPORT_EPS + 0.12 && d < bestD) { best = p; bestD = d; }
    }
    return best;
  }

  nearestStone(x, z) {
    const i = this.indexAt(z);
    let best = null, bestD = Infinity;
    for (const p of this.stones(i - 4, i + 5)) {
      const d = Math.abs(x - p.x) + Math.abs(z - p.z);
      if (d < bestD) { best = p; bestD = d; }
    }
    return { j: best.i, p: best };
  }

  cornerNear(z) {
    const i = this.indexAt(z);
    let best = null, bestD = Infinity;
    for (const p of this.stones(i - 4, i + 5)) {
      if (!p.corner) continue;
      const d = Math.abs(p.z - z) + Math.abs(p.x - this.px) * 0.15;
      if (d < bestD) { best = p; bestD = d; }
    }
    return best;
  }

  isBend(p) { return p.choice || this.countsAsCorner(p); }

  countsAsCorner(p) {
    if (!p.corner || p.turnFrom === 0) return p.corner;
    return same(this.turnedAt(p) ? -this.lat : this.lat, p.turnFrom);
  }

  // -------------------------------------------------------------- laying the track

  buildDrill(kind) {
    const lay = n => { for (let k = 0; k < n; k++) this.drillStone(); return this.platforms.at(-1); };
    if (kind === 'turn') {
      const bend = lay(5);
      bend.corner = true;
      this.glat = -this.glat;
      bend.exit = this.glat;
      lay(5);
      this.drillMark = bend.i;
    } else if (kind === 'bomb') {
      lay(5).bomb = true;
      this.drillMark = lay(1).i;
      lay(4);
    } else if (kind === 'line') {
      lay(3);
      for (let k = 0; k < 3; k++) Object.assign(lay(1), { lineId: 1, lineAt: k });
      this.drillMark = this.platforms.at(-1).i;
      lay(4);
    }
    this.speed = PRACTICE_SPEED;
  }

  drillStone() {
    this.advance();
    this.platforms.push(stone(this.platforms.length, this.gx, this.gz, this.glat, 1.14));
  }

  advance() {
    if (this.platforms.length === 0) return;
    this.gx += this.glat;
    this.gz += 1;
  }

  /** Lays the track up to `limit`. */
  ensure(limit) {
    if (this.practice) return;
    while (this.platforms.length === 0 || this.gz < limit) {
      const i = this.platforms.length;
      if (i > 0 && i === this.forkAt) {
        if (this.forkFits(i)) {
          this.placeFork();
          continue;
        }
        this.forkAt++;
      }
      if (this.left <= 0) {
        if (i > 0) {
          this.glat = -this.glat;
          const prev = this.platforms[i - 1];
          if (prev.corner) prev.exit = this.glat;
        }
        this.startLeg();
      }
      this.advance();
      const p = stone(i, this.gx, this.gz, this.glat, radiusFor(i));
      p.corner = this.left === 1;
      p.gateTo = this.gateAt.get(i) ?? 0;
      if (isLantern(i)) {
        p.lantern = true;
        p.r = Math.min(1.40, p.r + 0.24);
      }
      this.platforms.push(p);
      this.left--;
      if (p.corner) this.maybeHazard(p.i);
    }
  }

  startLeg() {
    this.left = this.rollLeg();
    this.leg++;
    this.legStart = this.platforms.length;
  }

  /** How many stones the next straight has. */
  rollLeg() {
    const scripted = [3, 3, 2][this.leg];
    if (scripted) return scripted;
    const count = this.platforms.length;
    let n = count < 18 ? this.rng.pick([2, 3, 4, 5], [1, 4, 4, 2])
      : count < 48 ? this.rng.pick([1, 2, 3, 4, 5], [2, 4, 4, 3, 1])
      : this.rng.pick([1, 2, 3, 4], [4, 4, 3, 2]);
    if (n <= 1 && this.shortLegs >= 2) n = 2;
    this.shortLegs = n <= 1 ? this.shortLegs + 1 : 0;
    return n;
  }

  /** A fork's arms never hold a lantern, and neither does the stone it splits from. */
  forkFits(start) {
    for (let i = start - 1; i < start + FORK_LEN; i++) if (isLantern(i)) return false;
    return start >= FORK_FIRST;
  }

  placeFork() {
    const start = this.platforms.length;
    const split = this.platforms[start - 1];
    const h = split.lat;
    split.corner = false;
    split.choice = true;
    split.exit = -h;
    const out = [1, 2, 3, 2, 1, 0]; // how far each stone is from the middle
    const gemOnArm = this.rng.float() < 0.5;
    const color = this.rng.int(0, GEM_KINDS - 1);
    for (let n = 0; n < FORK_LEN; n++) {
      const i = start + n, z = split.z + n + 1, lat = n < 3 ? h : -h;
      const p = stone(i, split.x + out[n] * h, z, lat, radiusFor(i));
      p.gateTo = this.gateAt.get(i) ?? 0;
      if (n === 2) {
        p.corner = true;
        p.exit = -h;
        if (!gemOnArm) p.gem = color;
      }
      if (n === FORK_LEN - 1) {
        p.corner = true;
        p.exit = h;
        p.turnFrom = -h;
      } else {
        p.alt = stone(i, split.x - out[n] * h, z, -lat, p.r);
        if (n === 2) {
          p.alt.corner = true;
          p.alt.exit = h;
          if (gemOnArm) p.alt.gem = color;
        }
      }
      this.platforms.push(p);
      this.gx = p.x;
      this.gz = p.z;
    }
    this.glat = h;
    this.startLeg();
    this.forkAt = start + FORK_GAP;
  }

  /** Puts a Rift or a Tether on the straight that ends at `corner`, some of the time. */
  maybeHazard(corner) {
    const windows = [];
    for (let a = this.legStart; a < corner - 2; a++) if (this.windowOk(a)) windows.push(a);
    if (windows.length === 0) return;
    let gate = 0;
    while (gate < 80 && Run.gateStone(gate + 1) <= windows[0] + 1) gate++;
    if (this.rng.float() > clamp(0.10 + gate * 0.08, 0, 0.60)) return;
    const a = windows[this.rng.int(0, windows.length - 1)];
    if (this.rng.float() < 0.5) {
      this.platforms[a + 1].bomb = true;
      return;
    }
    const lineId = this.lines++;
    for (let k = 0; k < 3; k++) Object.assign(this.platforms[a + k], { lineId, lineAt: k });
  }

  /** Whether the three stones from `a` are plain and straight. */
  windowOk(a) {
    if (this.blocked(a) || this.blocked(a + 1) || this.blocked(a + 2)) return false;
    const [p, q, r] = this.platforms.slice(a, a + 3);
    return p.lat === q.lat && q.lat === r.lat;
  }

  blocked(i) {
    const p = this.platforms[i];
    if (!p) return true;
    if (p.corner || p.choice || p.lantern || p.bomb || p.lineId !== 0) return true;
    if (p.gem >= 0 || p.alt || p.gateTo > 0 || p.turnFrom !== 0) return true;
    return i >= this.forkAt - 1 && i < this.forkAt + FORK_LEN;
  }

  // -------------------------------------------------------------- the bot

  /** Plays the next `dt` seconds' presses. Used by `?bot=1`, How to play's scenes, and the tests. */
  botTick(dt) {
    this.clearHazards();
    if (this.hopping) return;
    if (!this.botAim || this.lat * this.botAim.exit > 0) this.botAim = this.nextCorner(this.pz - 0.25, this.onArm());
    if (!this.botAim || this.lat * this.botAim.exit > 0) return;
    if (this.pz < this.botAim.z && this.pz + this.speed * dt >= this.botAim.z) {
      this.flip();
      this.botAim = null;
    }
  }

  clearHazards() {
    if (!this.alive) return;
    this.ensure(this.pz + 8);
    if (this.lineHold !== 0 && this.pz >= this.lineEndZ - 0.45) this.setHolding(false);
    if (this.hopping) return;
    if (this.bombWindow()) {
      this.press();
    } else if (this.lineHold === 0 && this.lineWindow()) {
      this.setHolding(true);
      this.press();
    }
  }

  /** The next bend from `z` on. `arm` is whether the spark rides a fork's other branch. */
  nextCorner(z, arm) {
    for (let i = Math.max(0, Math.floor(z)); i < this.platforms.length; i++) {
      const main = this.platforms[i];
      const p = arm && main.alt ? main.alt : main;
      if (!p.corner || p.z < z - 0.08) continue;
      if (arm && p.turnFrom !== 0) continue;
      return p;
    }
    return null;
  }

  onArm() {
    const i = this.indexAt(this.pz);
    for (let j = Math.max(0, i - 1); j < Math.min(i + 4, this.platforms.length); j++) {
      const p = this.platforms[j];
      if (!p.alt) continue;
      const arm = Math.abs(this.px - p.alt.x) + Math.abs(this.pz - p.alt.z);
      const main = Math.abs(this.px - p.x) + Math.abs(this.pz - p.z);
      if (arm + 0.08 < main) return true;
    }
    return false;
  }
}
