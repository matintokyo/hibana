# Hibana

A one-tap arcade game. A spark races along a chain of stones over a night sea. Tap to veer at each bend. Hop the bombs, and hold through the lines of light. Miss, and it goes out.

The run gets faster, the stones get tighter, and a clean line is worth more than a sloppy one. Your best score is kept on this machine.

## Play

Install [Godot 4.7](https://godotengine.org/) or newer, then from this folder:

```
godot --path .
```

Or open the project in the Godot editor and press F5.

The window is portrait. Resize it if you want a larger view; the game fills the window.

## Play in a browser

A browser build is already in `web/`. It needs a local server. Opening `index.html` directly will not run.

From the `web` folder:

```
python3 -m http.server 8741
```

Then open http://127.0.0.1:8741

Tap, click, or Space works the same as in the desktop build. The first tap also starts the sound. To rebuild it, install the Godot 4.7.2 web export templates and use Project, Export, Web.

## Controls

| Input | Action |
| --- | --- |
| Tap, click, or Space | Veer at a bend. Tap the stone before a bomb to hop it. Hold across a light line. On the title and the result screen, this starts the next run. |
| Esc | Pause while you are running |
| M, or the speaker | Mute |

The first bend is marked **TAP** until you clear one. After that, the path itself is the tell: veer as you reach the corner stone.

A bomb sits on a straight stone. Tap while you are on the stone before it and the spark hops it, still facing the same way. A light line runs along three stones: press on the first and hold until the last. A tone stays with that hold and gives way to the clear note at the end. Missing either one ends the run. The first bomb is marked **JUMP**, and the first line **HOLD**, once each.

## Scoring

- Every stone you cross is one point, times your multiplier. The run starts at ×1.
- A veer through the middle of a bend is a **perfect**. Each perfect in a row raises the multiplier by one, and that number is shown under the score. Miss the center and it drops back to ×1.
- Every fifth perfect in a row is a **blaze**.
- Crystals on the stones are worth an extra point, times the multiplier, if your line is clean.
- Every seventh bend is a lantern: a wider stone worth two extra points, times the multiplier.

The number at the top is the one to beat. It turns gold when you pass your best.

Speed stays flat during a gate, then steps up when you pass through the next one. Each gate is a whole phrase and ends on a downbeat: 1 bar, then 2, 4, 6, 8, 12, and 16 bars. Later gates stay at 16. The stone color changes with the gate, and the gate number under the score is how far the run got. The run does not pause between gates. Each gate is an arch over a stone. The number on the arch is the gate you enter by passing through it.

## Art

Sprites are generated, not drawn by hand:

```
python3 tools/generate_art.py
```

That needs [Pillow](https://python-pillow.org/). The PNGs in `assets/sprites/` are the ones the game loads.

The wordmark uses [Inter](https://rsms.me/inter/), licensed under the SIL Open Font License. The license is in `assets/fonts/OFL.txt`.
