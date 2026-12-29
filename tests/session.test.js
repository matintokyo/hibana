import test from 'node:test';
import assert from 'node:assert/strict';
import { Session } from '../src/session.js';
import { LESSONS } from '../src/lessons.js';
import { formatSave, parseSave, cleanName, ranked, keepers } from '../src/save.js';
import { drumsAt, bassAt } from '../src/audio.js';

/** A session in the middle of a practice. */
function practice(kind) {
  const session = new Session();
  session.showCard(LESSONS.findIndex(l => l.scene === kind));
  session.nextCard();
  return session;
}

const idle = { down: false, up: false, escape: false, hidden: false, pos: [-1, -1], downAgo: 0 };

test('the game runs at the same speed at any frame rate', () => {
  const reach = [120, 60, 27, 15].map(fps => {
    const session = practice('bomb');
    for (let i = 0; i < 2 * fps; i++) session.update(1 / fps, idle);
    return session.run.pz;
  });
  for (const z of reach) assert.ok(Math.abs(z - 2 * 1.55) < 1e-6, `${reach}`);
});

test('a press acts at the moment it came, not at the end of the frame', () => {
  const session = practice('turn');
  const bend = session.run.platforms[session.run.drillMark].z, speed = session.run.speed;
  session.update((bend - 0.02) / speed, idle); // just short of the bend
  // One slow frame in which the press came 20 ms before the end.
  const events = session.update(0.05, { ...idle, down: true, downAgo: 0.02 });
  assert.ok(events.some(e => e.type === 'perfect'));
  assert.ok(Math.abs(session.run.pz - (bend - 0.02 + 0.05 * speed)) < 1e-6);
});

test('hiding the page pauses a run, and a press resumes it', () => {
  const session = new Session();
  session.startRun();
  session.update(1 / 60, { ...idle, hidden: true });
  assert.equal(session.phase, 'paused');
  session.update(1 / 60, { ...idle, down: true });
  assert.equal(session.phase, 'play');
});

test('every card shows what it explains just ahead of the spark', () => {
  const session = new Session();
  LESSONS.forEach(({ scene }, i) => {
    session.showCard(i);
    assert.ok(session.run.alive && session.cardFocus, scene);
    const ahead = session.cardFocus[1] - session.run.pz;
    if (scene === 'perfect') assert.match(session.floaters[0].text, /^PERFECT/);
    else if (scene !== 'start') assert.ok(ahead >= 1.6 && ahead <= 3.2, `${scene}: ${ahead}`);
  });
});

test('a fallen run reaches the result screen, asks for a name and keeps it', () => {
  let asked = null;
  const session = new Session(prefill => { asked = prefill; });
  session.startRun();
  for (let i = 0; i < 600 && session.phase !== 'over'; i++) session.update(1 / 60, idle);
  assert.equal(session.phase, 'over');
  assert.equal(asked, '');
  session.nameRun(' Ember  Fox ');
  assert.equal(session.scores[0].name, 'Ember Fox');
  assert.equal(session.best, session.final.score);
});

const entry = (score, combo, gate, at) => ({ score, combo, gate, at, name: 'Ember Fox' });

test('a save reads back what was written', () => {
  const save = { scores: [entry(120, 5, 2, 10), entry(340, 2, 3, 20)], lastName: 'Ember Fox' };
  assert.deepEqual(parseSave(formatSave(save)), save);
});

test('a save from the Rust version still loads', () => {
  const { scores, lastName } = parseSave('5\nEmber Fox!\n1\n2 0 1 1798000003 Ember Fox!\n');
  assert.equal(lastName, 'Ember Fox!');
  assert.deepEqual(scores, [{ score: 2, combo: 0, gate: 1, at: 1798000003, name: 'Ember Fox!' }]);
});

test('a save from another version is discarded', () => {
  assert.deepEqual(parseSave('4\n1\n120 1 1 5\n').scores, []);
});

test('names are cleaned to what the game can show', () => {
  assert.equal(cleanName('  Ana  Rita '), 'Ana Rita');
  assert.equal(cleanName('Zoë ✨'), 'Zo');
  assert.equal(cleanName('A very long name indeed'), 'A very long');
  assert.equal(cleanName('   '), 'Player');
});

test('each list sorts by its own value, and a run stays while it is in any of them', () => {
  const runs = [entry(120, 5, 2, 10), entry(340, 2, 3, 20), entry(80, 9, 1, 30)];
  assert.deepEqual(['score', 'combo', 'gate'].map(tab => ranked(runs, tab)[0].at), [20, 30, 20]);
  const many = Array.from({ length: 12 }, (_, i) => entry(100 + i, 1, 5, 100 + i));
  assert.ok(keepers([...many, entry(1, 50, 1, 1)]).some(e => e.combo === 50));
  assert.ok(!keepers([...many, entry(1, 0, 1, 1)]).some(e => e.combo === 0));
});

test('every gate keeps a bass line, and the first bar opens on a kick', () => {
  for (let gate = 0; gate < 7; gate++) {
    const notes = Array.from({ length: 16 }, (_, step) => bassAt(step, gate)).filter(hz => hz > 0);
    assert.ok(notes.length >= 4, `gate ${gate}`);
  }
  assert.equal(bassAt(0, 0), 110);
  assert.equal(bassAt(2, 0), 165);
  assert.ok(drumsAt(0, 0) & 1);
});
