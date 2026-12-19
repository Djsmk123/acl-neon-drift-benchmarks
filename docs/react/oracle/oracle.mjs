// Hidden behavioural oracle for PULSE WARDEN. Usage: node oracle.mjs path/to/game.js
// Prints {"core":{passed,total},"combo":{passed,total},"failures":[...]} and never
// exits non-zero for failing cases, so the collector always gets counts.
import { pathToFileURL } from 'node:url';
import { resolve } from 'node:path';

function mulberry32(seed) {
  let a = seed >>> 0;
  return function () {
    a = (a + 0x6D2B79F5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}
function spawnAt(rng) {
  const side = Math.floor(rng() * 4);
  const pos = Math.floor(rng() * 9);
  return [{ x: pos, y: 0 }, { x: 8, y: pos }, { x: pos, y: 8 }, { x: 0, y: pos }][side];
}
function eq(actual, expected, what) {
  const a = JSON.stringify(actual);
  const e = JSON.stringify(expected);
  if (a !== e) throw new Error(`${what}: expected ${e}, got ${a}`);
}
const cells = (g) => g.enemies.map(({ x, y }) => ({ x, y }));
const snapshot = (g) => ({
  player: { x: g.player.x, y: g.player.y }, hp: g.hp, energy: g.energy, score: g.score,
  level: g.level, tick: g.tick, paused: g.paused, gameOver: g.gameOver,
  enemies: cells(g), lastPulseKills: g.lastPulseKills,
});
const FRESH = {
  player: { x: 4, y: 4 }, hp: 3, energy: 5, score: 0, level: 1, tick: 0,
  paused: false, gameOver: false, enemies: [], lastPulseKills: 0,
};

const core = {
  reset_state({ WardenGame, SIZE }) {
    eq(SIZE, 9, 'SIZE');
    eq(snapshot(new WardenGame()), FRESH, 'constructor');
    const g = new WardenGame({ seed: 3 });
    g.start();
    eq(snapshot(g), FRESH, 'start');
  },
  rng_exact({ createRng }) {
    const a = createRng(42);
    const b = mulberry32(42);
    for (let i = 0; i < 5; i++) eq(a(), b(), `createRng(42) value ${i}`);
  },
  restart_replays_seed({ WardenGame }) {
    const g = new WardenGame({ seed: 19 });
    for (let i = 0; i < 6; i++) g.step();
    const first = cells(g);
    g.move(1, 0);
    g.pulse();
    g.restart();
    eq(snapshot(g), FRESH, 'restart');
    for (let i = 0; i < 6; i++) g.step();
    eq(cells(g), first, 'replayed spawn');
  },
  move_clamp({ WardenGame }) {
    const g = new WardenGame();
    for (let i = 0; i < 6; i++) g.move(-1, 0);
    for (let i = 0; i < 6; i++) g.move(0, 1);
    eq([g.player, g.hp, g.tick, g.score], [{ x: 0, y: 8 }, 3, 0, 0], 'clamped');
  },
  move_invalid_ignored({ WardenGame }) {
    const g = new WardenGame();
    g.move(1, 1); g.move(2, 0); g.move(0, 0); g.move(0, -2);
    eq(g.player, { x: 4, y: 4 }, 'invalid moves');
  },
  pause_guards({ WardenGame }) {
    const g = new WardenGame();
    g.enemies.push({ x: 5, y: 4 });
    g.togglePause();
    g.move(0, 1); g.step(); g.pulse();
    eq([g.paused, g.player, g.tick, g.energy, g.score, cells(g)],
      [true, { x: 4, y: 4 }, 0, 5, 0, [{ x: 5, y: 4 }]], 'paused');
    g.togglePause();
    g.move(0, 1);
    eq([g.paused, g.player], [false, { x: 4, y: 5 }], 'resumed');
  },
  move_hit_game_over({ WardenGame }) {
    const g = new WardenGame();
    g.hp = 1;
    g.enemies.push({ x: 5, y: 4 });
    g.move(1, 0);
    eq([g.hp, g.gameOver, cells(g)], [0, true, []], 'lethal move');
    g.togglePause(); g.step(); g.move(-1, 0);
    eq([g.paused, g.tick, g.player], [false, 0, { x: 5, y: 4 }], 'frozen after game over');
  },
  spark_x_first({ WardenGame }) {
    const g = new WardenGame();
    g.enemies.push({ x: 0, y: 0 }, { x: 4, y: 0 }, { x: 8, y: 8 });
    g.step();
    eq(cells(g), [{ x: 1, y: 0 }, { x: 4, y: 1 }, { x: 7, y: 8 }], 'spark movement');
  },
  step_collisions({ WardenGame }) {
    const g = new WardenGame();
    g.enemies.push({ x: 3, y: 4 }, { x: 0, y: 0 }, { x: 4, y: 5 });
    g.step();
    eq([g.tick, g.hp, g.gameOver, cells(g)], [1, 1, false, [{ x: 1, y: 0 }]], 'two hits');
  },
  step_game_over_skips_phases({ WardenGame }) {
    const g = new WardenGame();
    g.hp = 1;
    g.tick = 5;
    g.enemies.push({ x: 3, y: 4 });
    g.step();
    eq([g.tick, g.hp, g.gameOver, g.energy, cells(g)], [6, 0, true, 5, []], 'no spawn or regen');
    g.step();
    eq(g.tick, 6, 'no tick after game over');
  },
  energy_regen_cap({ WardenGame }) {
    const g = new WardenGame();
    g.energy = 9;
    const seen = [];
    for (let i = 0; i < 8; i++) { g.step(); seen.push(g.energy); }
    eq(seen, [9, 9, 9, 10, 10, 10, 10, 10], 'energy by tick');
  },
  spawn_deterministic({ WardenGame }) {
    const g = new WardenGame({ seed: 11 });
    const rng = mulberry32(11);
    const counts = [];
    for (let i = 0; i < 6; i++) { g.step(); counts.push(g.enemies.length); }
    eq(counts, [0, 0, 0, 0, 0, 1], 'spawn tick at level 1');
    eq(cells(g), [spawnAt(rng)], 'spawn position');
  },
  pulse_single_and_cost({ WardenGame }) {
    const g = new WardenGame();
    g.enemies.push({ x: 5, y: 5 }, { x: 6, y: 4 });
    g.pulse();
    eq([g.energy, g.score, g.lastPulseKills, g.level, cells(g)], [2, 5, 1, 1, [{ x: 6, y: 4 }]], 'one kill');
    g.enemies.push({ x: 4, y: 3 });
    g.pulse();
    eq([g.energy, g.score, g.enemies.length], [2, 5, 2], 'insufficient energy');
  },
};

const combo = {
  combo_two({ WardenGame }) {
    const g = new WardenGame();
    g.enemies.push({ x: 3, y: 3 }, { x: 5, y: 5 }, { x: 4, y: 6 });
    g.pulse();
    eq([g.score, g.lastPulseKills, cells(g)], [20, 2, [{ x: 4, y: 6 }]], 'two kills');
  },
  combo_three({ WardenGame }) {
    const g = new WardenGame();
    g.enemies.push({ x: 4, y: 3 }, { x: 4, y: 5 }, { x: 3, y: 4 });
    g.pulse();
    eq([g.score, g.lastPulseKills], [45, 3], 'three kills');
  },
  combo_levels_up({ WardenGame }) {
    const g = new WardenGame();
    g.energy = 10;
    g.enemies.push({ x: 3, y: 3 }, { x: 4, y: 3 }, { x: 5, y: 3 }, { x: 3, y: 5 }, { x: 5, y: 5 });
    g.pulse();
    eq([g.score, g.level, g.energy], [125, 2, 7], 'five kills');
  },
  level_shortens_spawn({ WardenGame }) {
    const g = new WardenGame({ seed: 5 });
    g.enemies.push({ x: 3, y: 3 }, { x: 4, y: 3 }, { x: 5, y: 3 }, { x: 3, y: 5 }, { x: 5, y: 5 });
    g.pulse();
    const counts = [];
    for (let i = 0; i < 5; i++) { g.step(); counts.push(g.enemies.length); }
    eq(counts, [0, 0, 0, 0, 1], 'level 2 spawns every 5 ticks');
  },
  empty_pulse_resets_kills({ WardenGame }) {
    const g = new WardenGame();
    g.energy = 6;
    g.enemies.push({ x: 3, y: 3 }, { x: 5, y: 5 });
    g.pulse();
    g.pulse();
    eq([g.score, g.lastPulseKills, g.energy], [20, 0, 0], 'empty pulse');
  },
};

async function main() {
  const file = process.argv[2];
  const report = { core: { passed: 0, total: 0 }, combo: { passed: 0, total: 0 }, failures: [] };
  let mod = null;
  try {
    mod = await import(pathToFileURL(resolve(file)).href);
  } catch (err) {
    report.failures.push({ case: 'import', error: String(err.message || err) });
  }
  for (const [group, cases] of Object.entries({ core, combo })) {
    for (const [name, run] of Object.entries(cases)) {
      report[group].total += 1;
      if (!mod) continue;
      try {
        run(mod);
        report[group].passed += 1;
      } catch (err) {
        report.failures.push({ case: `${group}/${name}`, error: String(err.message || err) });
      }
    }
  }
  console.log(JSON.stringify(report));
}

main();
