Build an original, polished, playable React game named PULSE WARDEN: a turn-based neon grid defense game. A warden drone holds a 9×9 reactor grid while sparks crawl in from the edges. The warden moves one cell at a time and can fire an energy pulse that destroys every adjacent spark. Dark arcade visual style with glowing cells, HUD with hit points, energy, score and level, pause/resume, game-over and restart. Responsive to phones and desktop.

## Files

The working directory already contains a Vite + React 19 scaffold: `package.json`, `index.html`, `vite.config.js` and `src/main.jsx`. `src/main.jsx` renders the default export of `src/App.jsx` and imports `src/App.css`. Do not modify these scaffold files and do not add dependencies; there is no network access or package installation.

Deliver exactly three files:

- `src/game.js`: pure JavaScript ES module with all game logic. No React, DOM, timers or `Math.random`.
- `src/App.jsx`: React UI that drives `src/game.js`.
- `src/App.css`: styles.

Do not claim checks you have not actually run.

## Exact game rules

`src/game.js` must export:

```js
export const SIZE = 9;
export function createRng(seed) { /* mulberry32, below */ }
export class WardenGame {
  constructor({ seed = 7 } = {});
  player;      // { x, y }, integers 0..8
  hp;          // integer
  energy;      // integer
  score;       // integer
  level;       // integer
  tick;        // integer
  paused;      // boolean
  gameOver;    // boolean
  enemies;     // live mutable Array<{ x, y }>, tests may push into it
  lastPulseKills; // integer
  start(); restart(); move(dx, dy); pulse(); togglePause(); step();
}
```

`createRng` must be exactly mulberry32:

```js
export function createRng(seed) {
  let a = seed >>> 0;
  return function () {
    a = (a + 0x6D2B79F5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}
```

- **Reset.** The constructor, `start()` and `restart()` all set: player `{x:4, y:4}`, hp 3, energy 5, score 0, level 1, tick 0, paused false, gameOver false, enemies `[]`, lastPulseKills 0, and reset the random stream to `createRng(seed)` with the constructor seed.
- **Guards.** `move`, `pulse` and `step` do nothing while paused or after gameOver. `togglePause` does nothing after gameOver.
- **move(dx, dy).** dx and dy are each -1, 0 or 1 with exactly one non-zero; otherwise ignore the call. Clamp the new position to 0..8. If one or more sparks occupy the new cell, hp decreases by 1 per spark (never below 0) and those sparks are removed. Moving never changes score or tick.
- **pulse().** Ignored if energy < 3. Otherwise energy decreases by 3. Every spark with Chebyshev distance ≤ 1 from the player (the 3×3 block centred on the player) is destroyed. Let k be the number destroyed: set lastPulseKills = k and add the combo score **5 × k × k** (one spark 5, two 20, three 45). Then set level = 1 + floor(score / 100).
- **step().** The fixed simulation tick, independent of display frame rate:
  1. tick increases by 1.
  2. Each spark, in array order, moves one cell toward the player: if its x differs from the player's, x moves one step toward it; otherwise if y differs, y moves one step toward it. A spark that lands on the player's cell reduces hp by 1 (never below 0) and is removed.
  3. If hp is 0, set gameOver = true and stop; skip the remaining phases.
  4. If tick is a multiple of 4, energy increases by 1 up to a maximum of 10.
  5. Spawn interval is max(3, 7 − level). If tick is a multiple of the interval, append exactly one spark: `side = Math.floor(rng() * 4)`, then `pos = Math.floor(rng() * 9)`. Side 0 is the top edge `{x:pos, y:0}`, 1 the right edge `{x:8, y:pos}`, 2 the bottom edge `{x:pos, y:8}`, 3 the left edge `{x:0, y:pos}`.
- A move that reduces hp to 0 also sets gameOver = true immediately. Score never changes except through pulse.

## UI

- Render the grid, warden and sparks from `WardenGame` state, with glowing neon cells and a visible pulse effect.
- Advance with `step()` on a 250 ms interval; clear timers on unmount.
- Keyboard: arrows or WASD to move, Space to pulse, P to pause or resume, R to restart.
- Buttons with these exact accessible labels: `Up`, `Down`, `Left`, `Right`, `Pulse`, `Pause` (shown as `Resume` while paused) and `Restart`.
- HUD shows hp, energy, score and level. Show a game-over panel with the final score and a Restart button.
- Restart replays the same seeded run.

## Acceptance contract

A trusted collector checks your delivery against this ACL contract before publication, with input `{"core_total": 13, "combo_total": 5, "token_budget": 32000}`:

```acl
contract PulseWarden v1.0 {
  input combo_total Int
  input core_total Int
  input token_budget Int
  output build_ok Bool
  output combo_passed Int
  output core_passed Int
  output output_tokens Int
  allow write "src/App.css"
  allow write "src/App.jsx"
  allow write "src/game.js"
  infer propose
  budget attempts 1
  budget calls 3
  ensure output.core_passed == input.core_total
  ensure output.build_ok == true
  ensure modified_files == 3
  ensure output.combo_passed == input.combo_total
  ensure output.output_tokens <= input.token_budget
}
```

How the collector fills the proposal: `writes` is every file you add or change, in path order; `modified_files` counts them and each counts against `budget calls`. `core_passed` and `combo_passed` are the numbers of hidden behavioural cases for the exact game rules that pass against `src/game.js` (combo cases cover pulse combo scoring, levels and spawn interval). `build_ok` is the exit status of `vite build`. `output_tokens` is your metered output token count for this whole session. `budget attempts 1` means there is no retry: the first delivery is accepted or rejected.
