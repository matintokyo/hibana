// How to play, in order: each move's card is followed by its practice, then
// the cards on scoring. `scene` is what the card shows behind its text, and for
// a move also the name of its practice track.

export const LESSONS = [
  {
    title: 'Veer',
    scene: 'turn',
    practice: true,
    button: 'Practice',
    text: `Your spark races along a path of stones.

Tap to veer: the spark turns to the other side.

Turn at each bend. Miss it and the spark falls off.`,
  },
  {
    title: 'Jump the Rift',
    scene: 'bomb',
    practice: true,
    button: 'Practice',
    text: `A Rift is a stone with a glowing red edge.

Tap while you are on the stone before it, and the spark jumps over.

Run over a Rift and the game ends.`,
  },
  {
    title: 'Hold the Tether',
    scene: 'line',
    practice: true,
    button: 'Practice',
    text: `A Tether runs across three stones, from a circle to a square.

Press on the circle and keep holding. Let go on the square.

Let go too early, or don't press at the circle, and the game ends.`,
  },
  {
    title: 'Points and bonus',
    scene: 'start',
    button: 'Next',
    text: `Every stone you pass adds 1 point to your score.

It also adds 1 to your bonus, collected at the next lantern.`,
  },
  {
    title: 'Perfect Combo',
    scene: 'perfect',
    button: 'Next',
    text: `Turn with the spark right over a bend's gold circle: that's a Perfect.

Each Perfect in a row adds 1 to your multiplier, starting from ×0.

Turn off center and the multiplier drops back to ×0.`,
  },
  {
    title: 'Lanterns',
    scene: 'lantern',
    button: 'Next',
    text: `A lantern waits at the end of every 16 stones.

Pass it to add your bonus, times your multiplier, to your score. Then the bonus starts again.

Fall before the next lantern and the bonus is lost.`,
  },
  {
    title: 'Gems',
    scene: 'gem',
    button: 'Done',
    text: `Gems wait where the path splits.

Each gem adds 50 to your bonus.

Collect all seven colors for 1000 points.`,
  },
];

/** What to do in each practice, shown under the track. */
export const PRACTICE = {
  turn: 'Tap when the spark is over the gold circle.',
  bomb: 'Tap on the stone just before the Rift.',
  line: 'Press on the circle. Let go on the square.',
};
