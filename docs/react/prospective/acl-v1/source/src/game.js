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
    this.start();
  }

  start() {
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

  restart() {
    this.start();
  }

  move(dx, dy) {
    if (this.paused || this.gameOver) return;
    const ok = (v) => v === -1 || v === 0 || v === 1;
    if (!ok(dx) || !ok(dy) || (dx !== 0) === (dy !== 0)) return;
    this.player.x = clamp(this.player.x + dx);
    this.player.y = clamp(this.player.y + dy);
    const { x, y } = this.player;
    const hit = this.enemies.filter((e) => e.x === x && e.y === y).length;
    if (hit > 0) {
      this.hp = Math.max(0, this.hp - hit);
      const rest = this.enemies.filter((e) => !(e.x === x && e.y === y));
      this.enemies.length = 0;
      this.enemies.push(...rest);
    }
    if (this.hp === 0) this.gameOver = true;
  }

  pulse() {
    if (this.paused || this.gameOver || this.energy < 3) return;
    this.energy -= 3;
    const { x, y } = this.player;
    const near = (e) => Math.max(Math.abs(e.x - x), Math.abs(e.y - y)) <= 1;
    const k = this.enemies.filter(near).length;
    const rest = this.enemies.filter((e) => !near(e));
    this.enemies.length = 0;
    this.enemies.push(...rest);
    this.lastPulseKills = k;
    this.score += 5 * k * k;
    this.level = 1 + Math.floor(this.score / 100);
  }

  togglePause() {
    if (this.gameOver) return;
    this.paused = !this.paused;
  }

  step() {
    if (this.paused || this.gameOver) return;
    this.tick += 1;
    const { x, y } = this.player;
    const survivors = [];
    for (const e of this.enemies) {
      if (e.x !== x) e.x += Math.sign(x - e.x);
      else if (e.y !== y) e.y += Math.sign(y - e.y);
      if (e.x === x && e.y === y) this.hp = Math.max(0, this.hp - 1);
      else survivors.push(e);
    }
    this.enemies.length = 0;
    this.enemies.push(...survivors);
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
