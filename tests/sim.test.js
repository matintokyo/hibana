import test from 'node:test';
import assert from 'node:assert/strict';
import { Run, BAR, SET_SCORE, DEATH } from '../src/sim.js';

const FRAME = 1 / 60;

function play(run, seconds, bot = true) {
  const events = [];
  for (let t = 0; t < seconds && run.alive; t += FRAME) {
    if (bot) run.botTick(FRAME);
    events.push(...run.step(FRAME));
  }
  return events;
}

for (const drill of ['turn', 'bomb', 'line']) {
  test(`the bot passes the ${drill} practice`, () => {
    const run = new Run(1, drill);
    play(run, 8);
    assert.ok(run.drillPassed);
  });
}

test('missing the bend falls', () => {
  const run = new Run(1, 'turn');
  play(run, 6, false);
  assert.ok(!run.alive);
});

test('an early release breaks the Tether', () => {
  const run = new Run(1, 'line');
  while (!run.lineWindow()) run.step(FRAME);
  run.setHolding(true);
  assert.equal(run.press(), 'line');
  run.setHolding(false);
  assert.deepEqual(run.step(FRAME), [{ type: 'die', reason: 'line' }]);
  assert.equal(DEATH.line, 'Tether broke');
});

test('running into a Rift ends the run', () => {
  const events = play(new Run(1, 'bomb'), 8, false);
  assert.deepEqual(events.at(-1), { type: 'die', reason: 'bomb' });
});

test('the bot survives generated runs', () => {
  for (let seed = 1; seed <= 40; seed++) {
    const run = new Run(seed);
    play(run, 60);
    assert.ok(run.alive, `seed ${seed} died at ${run.pz}`);
    assert.ok(run.perfects > 3);
  }
});

test('a lantern stands on every bar line and every gate', () => {
  const run = new Run(7);
  run.ensure(400);
  for (const p of run.platforms) {
    assert.equal(p.lantern, p.i > 0 && p.i % BAR === 0, `stone ${p.i}`);
    if (p.gateTo > 0) assert.ok(p.lantern);
  }
  assert.deepEqual([1, 2, 3].map(Run.gateStone), [16, 48, 112]);
});

test('a lantern banks the bonus times the multiplier, and each stone scores 1', () => {
  const run = new Run(3);
  let banks = 0;
  while (banks < 6) {
    run.botTick(FRAME);
    const before = run.score;
    const events = run.step(FRAME);
    assert.ok(run.alive);
    let gained = 0;
    for (const e of events) {
      if (e.type === 'land') gained += 1;
      if (e.type === 'gem' && e.set) gained += SET_SCORE;
      if (e.type === 'bank') {
        gained += e.bonus * e.mult;
        banks++;
        assert.equal(run.bonus, 0);
      }
    }
    assert.equal(run.score - before, gained);
  }
});

test('falling loses the bonus but keeps the stones', () => {
  const run = new Run(1);
  play(run, 10, false);
  assert.ok(!run.alive && run.bonus > 0);
  assert.equal(run.score, run.bonus);
});

/** Turns `at` stones from the center of the practice bend. */
function turnAt(at) {
  const run = new Run(1, 'turn');
  run.combo = 3;
  const bend = run.platforms[run.drillMark].z, passing = [];
  while (run.pz < bend + at) passing.push(...run.step(0.002));
  run.flip();
  return { run, bend, passing, next: run.step(0.001).map(e => e.type) };
}

test('a turn just off the center is a Perfect, judged the moment it happens', () => {
  for (const at of [-0.15, 0.15]) assert.ok(turnAt(at).next.includes('perfect'), `at ${at}`);
  const early = turnAt(-0.1);
  assert.ok(early.run.pz < early.bend);
});

test('passing the center is not yet a miss, and a turn off center resets the multiplier', () => {
  const { run, passing, next } = turnAt(0.4);
  assert.ok(!passing.some(e => e.type === 'break'));
  assert.ok(next.includes('break'));
  assert.equal(run.combo, 0);
});
