// What is kept between visits: each run's score, best combo and gate.

/**
 * While the game is in development, a save from another version is discarded
 * rather than converted.
 */
const VERSION = '5';
const KEY = 'hibana';

/** The High Scores lists. Each sorts by its own value. */
export const TABS = ['score', 'combo', 'gate'];

/** A list's top runs, best first, newest first among equals. */
export function ranked(scores, tab) {
  return [...scores].sort((a, b) => b[tab] - a[tab] || b.at - a.at).slice(0, 10);
}

/** The highest value on record, or 0. */
export const record = (scores, tab) => Math.max(0, ...scores.map(e => e[tab]));

/** Only the runs that are in the top ten of any list. */
export function keepers(scores) {
  return [...new Set(TABS.flatMap(tab => ranked(scores, tab)))];
}

/**
 * A name as the game can show it: letters, digits, spaces and the plain
 * punctuation the font has, at most 12 characters. Empty becomes "Player".
 */
export function cleanName(raw) {
  const kept = raw.replace(/[^A-Za-z0-9 .,'!?\-:;/&+()[\]]/g, '');
  return kept.trim().replace(/ +/g, ' ').slice(0, 12).trim() || 'Player';
}

export function formatSave({ scores, lastName }) {
  const rows = scores.map(e => `${e.score} ${e.combo} ${e.gate} ${e.at} ${e.name}\n`);
  return `${VERSION}\n${lastName}\n${scores.length}\n${rows.join('')}`;
}

export function parseSave(raw) {
  const [version, name = '', count, ...rows] = raw.split('\n');
  if (version !== VERSION) return { scores: [], lastName: '' };
  const scores = [];
  for (const row of rows.slice(0, Number(count) || 0)) {
    const m = /^(\d+) (\d+) (\d+) (\d+) ?(.*)$/.exec(row);
    if (!m || m[1] === '0') continue;
    const [score, combo, gate, at] = m.slice(1, 5).map(Number);
    scores.push({ score, combo, gate, at, name: cleanName(m[5]) });
  }
  const lastName = cleanName(name);
  return { scores, lastName: lastName === 'Player' ? '' : lastName };
}

// Storage can be turned off or full. The game then plays on without saving.
export function load() {
  try { return parseSave(localStorage.getItem(KEY) ?? ''); } catch { return parseSave(''); }
}

export function store(save) {
  try { localStorage.setItem(KEY, formatSave(save)); } catch { /* not saved */ }
}
