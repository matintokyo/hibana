# Hibana

A one-tap arcade game. A spark races along a chain of stones over a night sea. Tap to veer at each bend. Hop the bombs, and hold through the lines of light. Miss, and it goes out.

The run gets faster, the stones get tighter, and a clean line is worth more than a sloppy one.

The game is written in Rust and runs in the browser. On iPhone, Safari draws it with WebGPU, which is Metal on that phone. Other browsers use WebGPU where they have it and WebGL2 where they do not.

## Play

The built pages are in `rust/site`. They need a local server. Opening `index.html` directly will not run.

From `rust/site`:

```bash
python3 -m http.server 8741
```

Then open http://127.0.0.1:8741

Tap, click, or Space works. The first tap also starts the sound.

Two page options help when testing:

| Address | Effect |
| --- | --- |
| `?bot=1` | A bot starts a run and plays it. |
| `?gl=1` | Draws with WebGL2 even where WebGPU is available. |

## Controls

| Input | Action |
| --- | --- |
| Tap, click, Space, Enter, Up, or W | Veer at a bend. Tap on the stone before a bomb to hop it. Press on a light line and hold. |
| Release | Ends a hold. Release on the ring at the end of the line. |
| Esc, or the II button | Pause and continue. Esc also leaves How to play and High Scores. |

The run also pauses when the page is hidden. Tap or press Esc to continue.

## How a run works

The spark always moves forward and to one side at the same speed. A tap switches the side. The stones are diamonds, and leaving them ends the run.

**Bends.** Tap when the spark is at the middle of the bend. Too early and it falls off. Too late and it misses the turn.

**Lanterns.** A lantern stands on every bar line, every 16 stones. Passing one lights it, and it lights the track around it. The farther you go from it, the darker the track gets, until only the stones near the spark are lit. Bombs and lines light themselves, so they still show in the dark.

**Bombs.** A bomb is a red seal cut into a straight stone. Tap while you are on the stone before it and the spark hops it, still facing the same way. Land on it and the run ends.

**Hold & Release.** A line is cut into three straight stones: a circle on the first, a square on the last, and a channel between them, with light running from the circle to the square. Press on the circle, hold, and release on the square. The line turns green where you held. Letting go early, or passing the circle without holding, ends the run.

**Forks.** From the 20th stone, and every 32 stones after, the path splits into two branches that meet again. One branch carries a gem. Either branch is safe.

Bombs and lines appear more often at each gate, up to a limit.

The first bend is marked **TAP**, the first bomb **JUMP**, and the first line **HOLD** and **RELEASE**. Each mark stops once you have cleared one, and that is remembered.

When a run ends, the result screen names the cause: Too soon, Too late, Off the edge, The bomb, or Hold & Release.

## Scoring

Points go into a **pot** first, shown under the score with the multiplier beside it.

- Every stone you cross adds 1 to the pot.
- A veer through the middle of a bend is a **Perfect**. Each Perfect in a row adds 1 to the multiplier. A bend taken off center sets it back to ×0. The multiplier carries from one lantern to the next.
- At each lantern, the pot times the multiplier is added to your score, and the pot starts again from 0. At ×0, the pot banks nothing.
- A **gem** adds 50 to the pot. There are seven colors, shown as sockets under the pot. Collecting all seven adds 1000 straight to the score, then the set clears.
- If the run ends between lanterns, the pot is lost. The result screen shows how much.

The score turns gold when you pass your best.

## Gates

Speed stays flat within a gate and steps up when you pass through the next one, from 2.22 to 5.15 stones a second over the first seven gates. Each gate is an arch over a stone, with a lantern hanging under the number. The number is the gate you enter by passing through it. Gates sit on bar lines, so every gate is also a lantern.

The music is the track. Every stone plays the next sixteenth of a bar of drums and bass, so the tempo rises with the speed. A gate lasts a whole number of bars and ends on a downbeat: 1 bar, then 2, 4, 6, 8, 12, and 16. Later gates stay at 16. The colors change at every gate and repeat every four.

## How to play

The title screen's How to play shows six short cards, then three practice runs at a slow speed: a bend, a bomb, and a line. A practice run starts over until it is passed.

## Saves

The best score, the ten highest scores, and which marks you have cleared are kept in the browser's local storage under `hibana`. The save is versioned; scores from before lanterns banked the pot are not kept. The native build keeps them in a `hibana.save` file in the folder it runs from.

## Build

The pages in `rust/site` are built from `rust/`. Run these from the repository root:

```bash
cargo build --release --target wasm32-unknown-unknown --manifest-path rust/Cargo.toml
```

```bash
wasm-bindgen --out-dir rust/site --target web --no-typescript rust/target/wasm32-unknown-unknown/release/hibana.wasm
```

```bash
cp rust/index.html rust/site/index.html
```

That needs the `wasm32-unknown-unknown` Rust target and the `wasm-bindgen` command at the version in `rust/Cargo.lock`, which is 0.2.130:

```bash
rustup target add wasm32-unknown-unknown
```

```bash
cargo install wasm-bindgen-cli --version 0.2.130 --locked
```

There is also a desktop build, which has no sound. Add `--bot` to let the bot play:

```bash
cargo run --release --manifest-path rust/Cargo.toml --bin hibana-native
```

Run the tests:

```bash
cargo test --manifest-path rust/Cargo.toml
```

## Code

| File | What it does |
| --- | --- |
| `rust/src/sim.rs` | The rules: the track, its bends, forks and hazards, scoring, and the bot. It draws nothing. |
| `rust/src/session.rs` | Screens, camera, effects, the HUD, How to play, and saves. |
| `rust/src/app.rs` | The window, input, and the frame clock. |
| `rust/src/audio.rs` | Drums, bass, and effects, made with Web Audio in the browser. |
| `rust/src/gpu.rs`, `draw.rs`, `*.wgsl` | Drawing: the sky, the sprites, and the line marks. |
| `rust/src/atlas.rs` | Packs the sprites and the type into textures while loading. |
| `rust/src/marks.rs` | Builds the Hold & Release marks. |

## Art

Sprites are generated, not drawn by hand:

```bash
python3 tools/generate_art.py
```

That needs [Pillow](https://python-pillow.org/). It writes the PNGs in `assets/sprites/`, which the game builds in, and the page icons in `rust/site/`. It also writes preview pictures to `tools/preview/`, which is not kept in the repository.

The type is [Inter](https://rsms.me/inter/), licensed under the SIL Open Font License. The license is in `assets/fonts/OFL.txt`.
