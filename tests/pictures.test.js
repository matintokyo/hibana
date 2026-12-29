import test from 'node:test';
import assert from 'node:assert/strict';
import { SETS } from '../src/pictures.js';

const pictures = Object.assign({}, ...SETS.map(draw => draw()));
/** A pixel's red, green, blue and alpha. */
const at = ({ w, data }, x, y) => [...data.subarray((y * w + x) * 4, (y * w + x) * 4 + 4)];

test('every picture has all its pixels, and something to see', () => {
  assert.equal(Object.keys(pictures).length, 25);
  for (const [name, { w, h, data }] of Object.entries(pictures)) {
    assert.equal(data.length, w * h * 4, name);
    assert.ok(data.some((v, i) => i % 4 === 3 && v > 60), `${name} is empty`);
  }
});

test('stones are solid in the middle and clear at the corners', () => {
  for (const act of ['night', 'tide', 'storm', 'ember']) {
    const tile = pictures[`tile_${act}`];
    assert.equal(at(tile, 256, 160)[3], 255);
    assert.equal(at(tile, 0, 0)[3], 0);
  }
});

test('the hills repeat without a step, and the far ones fade out at their foot', () => {
  for (const name of ['ridge_far', 'ridge_near']) {
    const hills = pictures[name];
    const top = x => { let y = 0; while (at(hills, x, y)[3] < 128) y++; return y; };
    assert.ok(Math.abs(top(0) - top(hills.w - 1)) <= 8, name);
  }
  const { h } = pictures.ridge_far;
  assert.ok(at(pictures.ridge_far, 900, h - 1)[3] < 5);
});
