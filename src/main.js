// Starts the game: loads the art, picks a renderer, takes input, and runs the
// frame clock. The display paces the drawing.

import { loadArt } from './art.js';
import { createWebGpu } from './webgpu.js';
import { createWebGl } from './webgl.js';
import { Frame } from './frame.js';
import { Session } from './session.js';
import { Painter } from './painter.js';
import { Audio } from './audio.js';

const $ = id => document.getElementById(id);
const canvas = $('stage'), message = $('msg'), nameBox = $('namebox'), nameInput = $('name'), upright = $('upright');
const options = new URLSearchParams(location.search);
const bot = options.get('bot') === '1'; // ?bot=1 plays by itself
const forceGl = options.get('gl') === '1'; // ?gl=1 draws with WebGL2
/** A longer gap between frames than this, as after a stall, is cut short. */
const LONGEST_FRAME = 0.1;
/**
 * A phone held sideways. The game needs a tall screen, and Safari on iPhone
 * gives a page no way to lock the screen upright, so the game stops and asks.
 * The least width keeps an upright phone out when its keyboard is open.
 */
const sideways = matchMedia('(orientation: landscape) and (pointer: coarse) and (max-height: 500px) and (min-width: 500px)');

const audio = new Audio();
const session = new Session(askName);
const frame = new Frame();
const safe = getComputedStyle($('safe'));
let art, painter, renderer = null, last = null;

// -------------------------------------------------------------- input

const input = { bot };
function clearInput() { Object.assign(input, { down: false, up: false, escape: false, hidden: false, downAt: 0 }); }
clearInput();
input.pos = [0, 0];

function press(event) {
  audio.unlock();
  if (!input.down) input.downAt = event.timeStamp;
  input.down = true;
}

function release() {
  audio.unlock();
  input.up = true;
}

canvas.addEventListener('pointerdown', event => {
  if (event.button !== 0) return;
  input.pos = [event.clientX, event.clientY];
  press(event);
});
addEventListener('pointerup', event => { if (event.button === 0) release(); });
addEventListener('pointercancel', release);
// Long presses are part of the game, so they must not open a menu or a magnifier.
canvas.addEventListener('contextmenu', event => event.preventDefault());
canvas.addEventListener('touchstart', event => event.preventDefault(), { passive: false });

const KEYS = ['Space', 'Enter', 'ArrowUp', 'KeyW'];
addEventListener('keydown', event => {
  if (event.repeat || !nameBox.hidden) return;
  if (event.code === 'Escape') input.escape = true;
  if (!KEYS.includes(event.code)) return;
  event.preventDefault();
  input.pos = [-1, -1]; // a key is not over any button
  press(event);
});
addEventListener('keyup', event => { if (KEYS.includes(event.code) && nameBox.hidden) release(); });

// No frames come while the page is hidden, so the next one pauses the run.
document.addEventListener('visibilitychange', () => { if (document.hidden) input.hidden = true; });

// -------------------------------------------------------------- the name box

function askName(prefill) {
  nameInput.value = prefill;
  nameBox.hidden = false;
}

$('nameform').addEventListener('submit', event => {
  event.preventDefault();
  nameBox.hidden = true;
  nameInput.blur();
  session.nameRun(nameInput.value);
});

// -------------------------------------------------------------- the frame clock

function fit() {
  const scale = Math.max(1, devicePixelRatio), w = canvas.clientWidth, h = canvas.clientHeight;
  const px = Math.max(1, Math.round(w * scale)), py = Math.max(1, Math.round(h * scale));
  if (canvas.width !== px || canvas.height !== py || !renderer.sized) {
    canvas.width = px;
    canvas.height = py;
    renderer.resize(px, py);
    renderer.sized = true;
  }
  session.view = { w: Math.max(1, w), h: Math.max(1, h), top: parseFloat(safe.paddingTop) || 0, bottom: parseFloat(safe.paddingBottom) || 0 };
}

/**
 * Everything moves by the time that has really passed, so the game runs at the
 * same speed on a 60 Hz and a 120 Hz screen, and when a phone drops frames.
 */
function tick(now) {
  requestAnimationFrame(tick);
  if (!renderer) return;
  const dt = Math.min(LONGEST_FRAME, Math.max(0, (now - (last ?? now)) / 1000));
  last = now;
  fit();
  upright.hidden = !sideways.matches;
  if (sideways.matches) input.hidden = true; // stops the run, as leaving the page does
  input.downAgo = (now - input.downAt) / 1000;
  audio.play(session.update(dt, input));
  clearInput();
  painter.paint(session, frame);
  renderer.render(frame);
}

/** WebGPU where the browser has it, which is Metal on iPhone, and WebGL2 elsewhere. */
async function connect() {
  renderer = null;
  const gpu = forceGl ? null : await createWebGpu(canvas, art, reconnect).catch(() => null);
  renderer = gpu ?? createWebGl(canvas, art, reconnect);
  if (!renderer) throw new Error('This browser has neither WebGPU nor WebGL2.');
  console.log(`HIBANA draws with ${renderer.name}`);
}

/** The system took the GPU away, as iOS may from a page in the background. */
function reconnect() { connect().catch(fail); }

function fail(error) {
  message.textContent = error.message;
  message.className = 'error';
  message.hidden = false;
}

try {
  art = await loadArt();
  painter = new Painter(art);
  await connect();
  message.hidden = true;
  requestAnimationFrame(tick);
} catch (error) {
  fail(error);
}
