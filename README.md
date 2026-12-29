# Hibana

A one-tap arcade game. A spark races along a chain of stones over a night sea. Tap to veer at each bend. Hop the Rifts, and hold the Tethers. Miss, and it goes out.

The run gets faster, the stones get tighter, and a clean line is worth more than a sloppy one.

The game is plain JavaScript with no engine, no libraries and no build step. On iPhone, Safari draws it with WebGPU, which is Metal on that phone. Other browsers use WebGPU where they have it and WebGL2 where they do not.

## Play

The game is `index.html`, `src/` and `assets/`. GitHub Pages serves them as they are; there is nothing to build. Locally it needs a server; opening `index.html` directly will not run.

From the repository root:

```bash
python3 -m http.server 8741
```

Then open http://127.0.0.1:8741

Tap, click, or Space works. The menus are silent; the music starts with the run.

Two page options help when testing:

| Address | Effect |
| --- | --- |
| `?bot=1` | A bot starts a run and plays it. |
| `?gl=1` | Draws with WebGL2 even where WebGPU is available. |

## Controls

| Input | Action |
| --- | --- |
| Tap, click, Space, Enter, Up, or W | Veer at a bend. Tap on the stone before a Rift to hop it. Press on a Tether and hold. |
| Release | Ends a hold. Release on the square at the end of the Tether. |
| Esc, or the II button | Pause and continue. Esc also leaves How to play and High Scores. |

The run also pauses when the page is hidden. Tap or press Esc to continue.

The game is played upright. Safari on iPhone does not let a page lock the screen that way, so a phone held sideways pauses the run and shows a message to turn it back.

## How a run works

The spark always moves forward and to one side at the same speed. A tap switches the side. The stones are diamonds, and leaving them ends the run.

**Bends.** Tap when the spark is at the middle of the bend. Too early and it falls off. Too late and it misses the turn.

**Lanterns.** A lantern stands on every bar line, every 16 stones. Passing one lights it, and it lights the track around it. The farther you go from it, the darker the track gets, until only the stones near the spark are lit. Rifts and Tethers light themselves, so they still show in the dark.

**Rifts.** A Rift is a mine set into a straight stone: a plate of dark glass with a glowing trigger, a ring of warning stripes, and an edge glowing red. It turns green once hopped. Tap while you are on the stone before it and the spark hops it, still facing the same way. Land on it and the run ends.

**Tethers.** A Tether is cut into three straight stones: a circle on the first, a square on the last, and a channel between them, with light running from the circle to the square. Press on the circle, hold, and release on the square. The Tether turns green where you held. Letting go early, or passing the circle without holding, ends the run.

**Forks.** From the 20th stone, and every 32 stones after, the path splits into two branches that meet again. One branch carries a gem. Either branch is safe.

Rifts and Tethers appear more often at each gate, up to a limit.

Every run, the first two bends show their Perfect zone on the stone with **TAP** above it, the first Rift is marked **JUMP**, and the first Tether **HOLD** and **RELEASE**.

When a run ends, the result screen names the cause (Too soon, Too late, Off the edge, Into the Rift, or Tether broke) and shows the score, the run's best combo (the most Perfects in a row), and the gate reached. A record score has NEW BEST above it, and a record combo or gate is gold.

## Scoring

The score rises by 1 with every stone. Bigger points build up in the **lantern bonus**, shown under the score as BONUS with the multiplier beside it.

- Every stone you cross scores 1 straight away, and adds 1 to the bonus.
- A veer through the middle of a bend is a **Perfect**. Each Perfect in a row adds 1 to the multiplier. A bend taken off center sets it back to ×0. The multiplier carries from one lantern to the next.
- At each lantern, the bonus times the multiplier flies into your score, and the bonus starts again from 0. At ×0, it adds nothing.
- A **gem** adds 50 to the bonus. There are seven colors, shown as sockets under the bonus. Collecting all seven adds 1000 straight to the score, then the set clears.
- If the run ends between lanterns, the bonus is lost, but the points for the stones you crossed stay.

The score turns gold when you pass your best.

## Gates

Speed stays flat within a gate and steps up when you pass through the next one, from 2.22 to 5.15 stones a second over the first seven gates. Each gate is an arch over a stone, with a lantern hanging under the number. The number is the gate you enter by passing through it. Gates sit on bar lines, so every gate is also a lantern.

The music is the track. Every stone plays the next sixteenth of a bar of drums and bass, so the tempo rises with the speed. A gate lasts a whole number of bars and ends on a downbeat: 1 bar, then 2, 4, 6, 8, 12, and 16. Later gates stay at 16. The colors change at every gate and repeat every four.

## How to play

The title screen's How to play shows six short cards, then three practice runs at a slow speed: a bend, a Rift, and a Tether. A practice run starts over until it is passed.

## Saves

Each run's score, best combo and gate are kept in the browser's local storage under `hibana`. High Scores has a tab for each, listing the top ten runs by that value with the player's name. A run that makes any top ten asks for a name, filled in with the last one entered. The save is versioned, and while the game is in development a save from another version is simply discarded.

## Speed

Everything moves by the time that has really passed since the last frame, so the game runs at the same speed on a 60 Hz and a 120 Hz screen, and when a phone drops frames. A gap longer than 0.1 s, as after a stall, is cut short. A press counts at the moment it came, not at the start of the next frame.

## Test

Run the tests with [Node](https://nodejs.org/) 22 or later:

```bash
npm test
```

## Code

| File | What it does |
| --- | --- |
| `src/main.js` | Starts the game, takes input, and runs the frame clock. |
| `src/sim.js` | The rules: the track, its bends, forks and hazards, scoring, and the bot. It draws nothing. |
| `src/session.js` | Screens, camera, effects, How to play, and results. |
| `src/math.js` | The small sums the other files share. |
| `src/lessons.js`, `colors.js`, `save.js` | The How to play cards, the colors, and what is kept between visits. |
| `src/painter.js` | Turns the session into rectangles for each frame: the scene, the HUD, and the menus. |
| `src/marks.js` | Builds the Tether marks and the Perfect zone. |
| `src/frame.js` | What one frame draws, in the arrays that go to the GPU. |
| `src/webgpu.js`, `webgl.js` | The two renderers. Both draw the same frame, so a change to a shader goes in both. |
| `src/pictures.js` | Draws every picture, pixel by pixel, while the game loads. `pictures-worker.js` runs it off the page, in four parts at once. |
| `src/art.js` | Lays the pictures and the type out in textures. |
| `src/audio.js` | Drums, bass, and effects, made with Web Audio. |

## Art

The game downloads no pictures. `src/pictures.js` computes each one from formulas while the game loads: the stones, gates, lanterns, gems, moon and hills. They come out the same on every device. The only picture files are the page icons, `favicon.png` and `apple-touch-icon.png`, because browsers and iOS load those themselves.

The type is [Inter](https://rsms.me/inter/), licensed under the SIL Open Font License. The license is in `assets/fonts/OFL.txt`. The game loads `inter-500.woff2` and `inter-700.woff2`, which hold only the characters it uses. They are cut from Inter's full `Inter-Medium.ttf` and `Inter-Bold.ttf`, which are not kept here, with [fonttools](https://github.com/fonttools/fonttools):

```bash
pyftsubset Inter-Bold.ttf --unicodes="U+20-7E,U+D7,U+B7,U+2013,U+2014,U+2026" --layout-features="" --flavor=woff2 --output-file=assets/fonts/inter-700.woff2
```
