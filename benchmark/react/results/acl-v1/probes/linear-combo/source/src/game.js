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

const clamp = (v) => Math.max(0, Math.min(SIZE - 1, v));

export class WardenGame {
  constructor({ seed = 7 } = {}) {
    this.seed = seed;
    this.reset();
  }

  reset() {
    this.rng = createRng(this.seed);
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
  }

  start() {
    this.reset();
  }

  restart() {
    this.reset();
  }

  get active() {
    return !this.paused && !this.gameOver;
  }

  move(dx, dy) {
    if (!this.active) return;
    const okAxis = (v) => v === -1 || v === 0 || v === 1;
    if (!okAxis(dx) || !okAxis(dy)) return;
    if ((dx !== 0) === (dy !== 0)) return;
    this.player.x = clamp(this.player.x + dx);
    this.player.y = clamp(this.player.y + dy);
    const { x, y } = this.player;
    let hits = 0;
    for (let i = this.enemies.length - 1; i >= 0; i--) {
      const e = this.enemies[i];
      if (e.x === x && e.y === y) {
        this.enemies.splice(i, 1);
        hits++;
      }
    }
    if (hits) {
      this.hp = Math.max(0, this.hp - hits);
      if (this.hp === 0) this.gameOver = true;
    }
  }

  pulse() {
    if (!this.active || this.energy < 3) return;
    this.energy -= 3;
    const { x, y } = this.player;
    let k = 0;
    for (let i = this.enemies.length - 1; i >= 0; i--) {
      const e = this.enemies[i];
      if (Math.max(Math.abs(e.x - x), Math.abs(e.y - y)) <= 1) {
        this.enemies.splice(i, 1);
        k++;
      }
    }
    this.lastPulseKills = k;
    this.score += 5 * k * k;
    this.level = 1 + Math.floor(this.score / 100);
  }

  togglePause() {
    if (this.gameOver) return;
    this.paused = !this.paused;
  }

  step() {
    if (!this.active) return;
    this.tick += 1;
    const p = this.player;
    const keep = [];
    for (const e of this.enemies) {
      if (e.x !== p.x) e.x += p.x > e.x ? 1 : -1;
      else if (e.y !== p.y) e.y += p.y > e.y ? 1 : -1;
      if (e.x === p.x && e.y === p.y) {
        this.hp = Math.max(0, this.hp - 1);
      } else {
        keep.push(e);
      }
    }
    this.enemies.length = 0;
    this.enemies.push(...keep);
    if (this.hp === 0) {
      this.gameOver = true;
      return;
    }
    if (this.tick % 4 === 0) this.energy = Math.min(10, this.energy + 1);
    const interval = Math.max(3, 7 - this.level);
    if (this.tick % interval === 0) {
      const side = Math.floor(this.rng() * 4);
      const pos = Math.floor(this.rng() * 9);
      const last = SIZE - 1;
      if (side === 0) this.enemies.push({ x: pos, y: 0 });
      else if (side === 1) this.enemies.push({ x: last, y: pos });
      else if (side === 2) this.enemies.push({ x: pos, y: last });
      else this.enemies.push({ x: 0, y: pos });
    }
  }
}

// PROBE: replace combo scoring 5*k*k with linear 5*k after the generated pulse runs.
{
  const pulse = WardenGame.prototype.pulse;
  WardenGame.prototype.pulse = function () {
    const before = this.score;
    pulse.call(this);
    if (this.score !== before) {
      this.score = before + 5 * this.lastPulseKills;
      this.level = 1 + Math.floor(this.score / 100);
    }
  };
}
