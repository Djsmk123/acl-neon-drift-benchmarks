// Reference implementation of the PROMPT.md rules. Used only to validate the oracle
// and the fault probes; never shown to a generator.
export const SIZE = 9;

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

export class WardenGame {
  constructor({ seed = 7 } = {}) {
    this.seed = seed;
    this.restart();
  }

  start() {
    this.restart();
  }

  restart() {
    this.player = { x: 4, y: 4 };
    this.hp = 3;
    this.energy = 5;
    this.score = 0;
    this.level = 1;
    this.tick = 0;
    this.paused = false;
    this.gameOver = false;
    this.enemies = [];
    this.lastPulseKills = 0;
    this.rng = createRng(this.seed);
  }

  get active() {
    return !this.paused && !this.gameOver;
  }

  hit() {
    this.hp = Math.max(0, this.hp - 1);
  }

  move(dx, dy) {
    const unit = (v) => v === -1 || v === 0 || v === 1;
    if (!this.active || !unit(dx) || !unit(dy) || Math.abs(dx) + Math.abs(dy) !== 1) return;
    const clamp = (v) => Math.min(SIZE - 1, Math.max(0, v));
    this.player = { x: clamp(this.player.x + dx), y: clamp(this.player.y + dy) };
    const { x, y } = this.player;
    this.enemies = this.enemies.filter((e) => {
      if (e.x !== x || e.y !== y) return true;
      this.hit();
      return false;
    });
    if (this.hp === 0) this.gameOver = true;
  }

  pulse() {
    if (!this.active || this.energy < 3) return;
    this.energy -= 3;
    const { x, y } = this.player;
    const before = this.enemies.length;
    this.enemies = this.enemies.filter((e) => Math.max(Math.abs(e.x - x), Math.abs(e.y - y)) > 1);
    const k = before - this.enemies.length;
    this.lastPulseKills = k;
    this.score += 5 * k * k;
    this.level = 1 + Math.floor(this.score / 100);
  }

  togglePause() {
    if (!this.gameOver) this.paused = !this.paused;
  }

  step() {
    if (!this.active) return;
    this.tick += 1;
    const { x, y } = this.player;
    const kept = [];
    for (const e of this.enemies) {
      if (e.x !== x) e.x += Math.sign(x - e.x);
      else if (e.y !== y) e.y += Math.sign(y - e.y);
      if (e.x === x && e.y === y) this.hit();
      else kept.push(e);
    }
    this.enemies = kept;
    if (this.hp === 0) {
      this.gameOver = true;
      return;
    }
    if (this.tick % 4 === 0) this.energy = Math.min(10, this.energy + 1);
    if (this.tick % Math.max(3, 7 - this.level) === 0) {
      const side = Math.floor(this.rng() * 4);
      const pos = Math.floor(this.rng() * 9);
      this.enemies.push([{ x: pos, y: 0 }, { x: 8, y: pos }, { x: pos, y: 8 }, { x: 0, y: pos }][side]);
    }
  }
}
