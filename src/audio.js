// Drums, bass and effects, made with Web Audio. Notes are handed to the audio
// device ahead of time, so a slow frame never delays one. On iOS the context
// stays suspended until the first tap, which is what Safari requires.

const KICK = 1, HAT = 2, OPEN = 4, CLAP = 8, RIM = 16, CRASH = 32;

// The score: one step per stone, one bar per lantern, one row per gate.
const DRUMS = [
  [1, 0, 2, 0, 1, 0, 2, 0, 1, 0, 18, 0, 1, 0, 2, 0],
  [3, 0, 6, 0, 3, 0, 6, 0, 3, 0, 6, 0, 3, 0, 6, 0],
  [1, 16, 4, 0, 9, 0, 4, 16, 1, 16, 4, 0, 9, 0, 4, 16],
  [3, 0, 18, 0, 26, 0, 3, 0, 18, 0, 19, 0, 10, 0, 18, 0],
  [3, 2, 6, 2, 3, 2, 2, 2, 3, 2, 2, 2, 11, 2, 6, 2],
  [1, 0, 4, 0, 9, 0, 4, 0, 1, 0, 4, 0, 9, 0, 4, 0],
  [35, 2, 6, 2, 11, 2, 6, 2, 3, 2, 6, 2, 11, 2, 6, 2],
];
// The bass plays on even steps only, so a row holds every other step.
const BASS = [
  [110, 165, 110, 165, 110, 165, 110, 165],
  [110, 165, 110, 165, 130.81, 196.22, 110, 165],
  [110, 165, 130.81, 196.22, 110, 165, 196, 294],
  [110, 165, 0, 110, 0, 130.81, 0, 196.22],
  [110, 165, 146.83, 220.25, 110, 165, 130.81, 196.22],
  [110, 165, 110, 165, 164.81, 247.22, 110, 165],
  [110, 165, 130.81, 196.22, 146.83, 220.25, 164.81, 247.22],
];

const tier = gate => Math.min(6, Math.max(0, gate));
/** From the eighth gate on, the last row repeats with a change each gate. */
const variation = gate => gate < 7 ? 0 : (gate - 6) % 3 + 1;

export function drumsAt(step, gate) {
  const bits = DRUMS[tier(gate)][step % 16];
  return variation(gate) === 2 && step % 8 === 2 ? bits | CLAP : bits;
}

export function bassAt(step, gate) {
  if (step % 2) return 0;
  return BASS[tier(gate)][step % 16 / 2] * (variation(gate) === 1 ? 2 : 1);
}

export class Audio {
  constructor() {
    this.paused = false;
    this.ctx = null;
    try { this.ctx = new AudioContext(); } catch { return; } // no sound here
    this.master = this.ctx.createGain();
    this.master.gain.value = 0.85;
    this.master.connect(this.ctx.destination);
    this.hiss = noiseBuffer(this.ctx);
    // Beats are scheduled ahead and play through their own bus, so a pause or
    // a fall can cut beats that are already scheduled.
    this.beats = this.ctx.createGain();
    this.beats.connect(this.master);
    // While a beat is being scheduled: where its voices go, and when they start.
    this.out = this.master;
    this.ahead = 0;
    this.line = null;
  }

  /** Call from a press: browsers start sound only then. */
  unlock() {
    if (this.ctx && this.ctx.state !== 'running') this.ctx.resume().catch(() => {});
  }

  play(cues) {
    for (const cue of cues) {
      if (cue.type === 'pause') this.paused = true;
      if (cue.type === 'begin' || cue.type === 'title') this.paused = false;
      if (this.paused && !['pause', 'die', 'button'].includes(cue.type)) continue;
      if (this.ctx) this.cue(cue);
    }
  }

  cue(cue) {
    switch (cue.type) {
      case 'begin':
        this.silence();
        this.stone(0, 0); // a run opens on its downbeat
        break;
      case 'title': // the menus are silent
      case 'pause':
        this.silence();
        break;
      case 'die':
        this.silence();
        this.tone(360, 0, 0.42, 0.18);
        this.noise(0.38, 0.16);
        break;
      case 'button': // a soft, bright click, unlike any beat
        this.tone(1320, 0, 0.05, 0.06);
        this.tone(1980, 0, 0.035, 0.025);
        break;
      case 'stone': // `delay` seconds from now, when the spark crosses its center
        this.ahead = cue.delay;
        this.out = this.beats;
        this.stone(cue.index, cue.gate);
        this.out = this.master;
        this.ahead = 0;
        break;
      case 'tap':
        this.tone(720, 0, 0.045, 0.16);
        this.noise(0.03, 0.05);
        break;
      case 'perfect': {
        const base = cue.combo >= 5 ? 587 : 523;
        [1, 1.25, 1.5].forEach((k, i) => this.tone(base * k, i * 0.042, 0.16, 0.11));
        break;
      }
      case 'hop':
        this.tone(988, 0, 0.055, 0.07);
        break;
      case 'lineBegin':
        this.startLine();
        break;
      case 'lineClear':
        this.stopLine();
        this.tone(740, 0, 0.16, 0.065);
        this.tone(1174, 0, 0.18, 0.04);
        break;
      case 'bank': // `gained` is what reached the score
        if (cue.gained > 0) {
          this.tone(392, 0, 0.20, 0.08);
          this.tone(784, 0, 0.16, 0.05);
          this.tone(1046, 0.06, 0.22, 0.05);
        } else {
          this.tone(196, 0, 0.26, 0.07);
        }
        break;
      case 'gate':
        this.tone(494, 0, 0.12, 0.09);
        this.tone(740, 0, 0.16, 0.07);
        break;
      case 'gem':
        this.tone(1174, 0, 0.18, 0.10);
        this.tone(1760, 0, 0.14, 0.05);
        break;
      case 'gemSet':
        [392, 523, 659, 784, 1046, 1318].forEach((f, i) => this.tone(f, i * 0.055, 0.42, 0.12));
        this.tone(1568, 0, 0.55, 0.06);
        break;
      case 'fanfare':
        [523, 659, 784, 1046, 1318].forEach((f, i) => this.tone(f, i * 0.07, 0.28, 0.12));
        break;
    }
  }

  get now() { return this.ctx.currentTime + this.ahead; }

  /** Cuts everything scheduled or held, and starts a fresh bus for new beats. */
  silence() {
    this.beats.gain.value = 0;
    this.beats.disconnect();
    this.beats = this.ctx.createGain();
    this.beats.connect(this.master);
    this.stopLine();
  }

  voice(freq) {
    const osc = this.ctx.createOscillator(), gain = this.ctx.createGain();
    osc.frequency.value = freq;
    osc.connect(gain);
    return { osc, gain };
  }

  tone(freq, delay, dur, level) {
    const { osc, gain } = this.voice(freq), t = this.now + delay;
    gain.gain.setValueAtTime(0.0001, t);
    gain.gain.exponentialRampToValueAtTime(level, t + 0.012);
    gain.gain.exponentialRampToValueAtTime(0.0001, t + dur);
    gain.connect(this.out);
    osc.start(t);
    osc.stop(t + dur + 0.02);
  }

  noise(dur, level) {
    const src = this.ctx.createBufferSource(), gain = this.ctx.createGain(), t = this.now;
    src.buffer = this.hiss;
    gain.gain.setValueAtTime(level, t);
    gain.gain.exponentialRampToValueAtTime(0.0001, t + dur);
    src.connect(gain);
    gain.connect(this.out);
    src.start(t);
    src.stop(t + dur + 0.02);
  }

  /** The beat of stone `index`. */
  stone(index, gate) {
    const step = index % 16, bits = drumsAt(step, gate);
    if (bits & OPEN) this.noise(0.07, 0.075);
    else if (bits & HAT) this.noise(0.03, 0.055);
    else this.noise(0.025, 0.038);
    if (bits & KICK) {
      this.kick();
      this.noise(0.016, 0.055);
    }
    if (bits & CLAP) this.noise(0.09, 0.085);
    if (bits & RIM) this.tone(880, 0, 0.035, 0.045);
    if (bits & CRASH) this.noise(0.18, 0.05);
    const hz = bassAt(step, gate);
    if (hz > 0) {
      this.pulse(hz, 0.10);
      this.pulse(hz * 2, 0.032);
    }
    if (variation(gate) === 3 && step === 0) this.tone(523, 0, 0.09, 0.07);
  }

  /**
   * One bass note, a new voice each time. An oscillator started while the page
   * is still silent stays silent on Safari after the context resumes.
   */
  pulse(hz, level) {
    const { osc, gain } = this.voice(hz), t = this.now;
    gain.gain.value = 0;
    gain.gain.setValueAtTime(level, t);
    gain.gain.setTargetAtTime(0, t, 1 / 12);
    gain.connect(this.out);
    osc.start(t);
    osc.stop(t + 0.5);
  }

  kick() {
    const { osc, gain } = this.voice(156), t = this.now;
    osc.frequency.setValueAtTime(156, t);
    osc.frequency.linearRampToValueAtTime(36, t + 0.10);
    gain.gain.setValueAtTime(0.20, t);
    gain.gain.linearRampToValueAtTime(0.0001, t + 0.10);
    gain.connect(this.out);
    osc.start(t);
    osc.stop(t + 0.12);
  }

  /** The tone held along a Tether. Made on the first press, once Safari allows sound. */
  startLine() {
    this.line ??= [[659.25, 0.062], [988, 0.028]].map(([hz, level]) => {
      const { osc, gain } = this.voice(hz);
      gain.gain.value = 0;
      gain.connect(this.master);
      osc.start();
      return { gain, level };
    });
    for (const { gain, level } of this.line) {
      gain.gain.cancelScheduledValues(this.now);
      gain.gain.setValueAtTime(0.0001, this.now);
      gain.gain.setTargetAtTime(level, this.now, 0.03);
    }
  }

  stopLine() {
    for (const { gain } of this.line ?? []) {
      gain.gain.cancelScheduledValues(this.now);
      gain.gain.setValueAtTime(0, this.now);
    }
  }
}

function noiseBuffer(ctx) {
  const buffer = ctx.createBuffer(1, ctx.sampleRate, ctx.sampleRate);
  const data = buffer.getChannelData(0);
  for (let i = 0; i < data.length; i++) data[i] = Math.random() * 2 - 1;
  return buffer;
}
