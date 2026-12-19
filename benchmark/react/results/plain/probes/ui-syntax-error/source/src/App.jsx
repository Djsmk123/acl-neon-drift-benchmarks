import { useCallback, useEffect, useReducer, useRef, useState } from 'react';
import { SIZE, WardenGame } from './game.js';

const KEYS = {
  ArrowUp: ['move', 0, -1], w: ['move', 0, -1], W: ['move', 0, -1],
  ArrowDown: ['move', 0, 1], s: ['move', 0, 1], S: ['move', 0, 1],
  ArrowLeft: ['move', -1, 0], a: ['move', -1, 0], A: ['move', -1, 0],
  ArrowRight: ['move', 1, 0], d: ['move', 1, 0], D: ['move', 1, 0],
  ' ': ['pulse'], p: ['pause'], P: ['pause'], r: ['restart'], R: ['restart'],
};

export default function App() {
  const gameRef = useRef(null);
  if (!gameRef.current) gameRef.current = new WardenGame({ seed: 7 });
  const game = gameRef.current;
  const [, redraw] = useReducer((n) => n + 1, 0);
  const [pulseFx, setPulseFx] = useState(0);

  const act = useCallback((name, dx, dy) => {
    const g = gameRef.current;
    if (name === 'move') g.move(dx, dy);
    else if (name === 'pulse') {
      const before = g.energy;
      g.pulse();
      if (g.energy !== before) setPulseFx((n) => n + 1);
    } else if (name === 'pause') g.togglePause();
    else if (name === 'restart') {
      g.restart();
      setPulseFx(0);
    }
    redraw();
  }, []);

  useEffect(() => {
    const id = setInterval(() => {
      gameRef.current.step();
      redraw();
    }, 250);
    return () => clearInterval(id);
  }, []);

  useEffect(() => {
    const onKey = (e) => {
      if (e.ctrlKey || e.metaKey || e.altKey) return;
      const a = KEYS[e.key];
      if (!a) return;
      e.preventDefault();
      if (e.repeat && a[0] !== 'move') return;
      act(...a);
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [act]);

  const { player, enemies } = game;
  const counts = new Map();
  for (const e of enemies) counts.set(e.y * SIZE + e.x, (counts.get(e.y * SIZE + e.x) || 0) + 1);

  const cells = [];
  for (let y = 0; y < SIZE; y++) {
    for (let x = 0; x < SIZE; x++) {
      const isP = x === player.x && y === player.y;
      const n = counts.get(y * SIZE + x) || 0;
      const inRange = Math.max(Math.abs(x - player.x), Math.abs(y - player.y)) <= 1;
      const cls = ['cell'];
      if (inRange && game.energy >= 3 && !game.gameOver) cls.push('range');
      if (pulseFx > 0 && inRange) cls.push('fx');
      cells.push(
        <div key={`${x}-${y}-${inRange ? pulseFx : 0}`} className={cls.join(' ')}>
          {isP && <span className="warden" />}
          {n > 0 && !isP && <span className="spark" />}
        </div>
      );
    }
  }

  const dpad = (label, glyph, dx, dy, cn) => (
    <button className={`btn pad ${cn}`} aria-label={label} onClick={() => act('move', dx, dy)}>
      {glyph}
    </button>
  );

  return (
    <main className="app">
      <h1 className="title">PULSE WARDEN</h1>
      <section className="hud" aria-label="Status">
        <div className="stat"><span>HP</span><b data-testid="hp">{'♥'.repeat(game.hp) || '0'}<i className="num"> {game.hp}</i></b></div>
        <div className="stat"><span>ENERGY</span><b>{game.energy}<i className="num">/10</i></b></div>
        <div className="stat"><span>SCORE</span><b>{game.score}</b></div>
        <div className="stat"><span>LEVEL</span><b>{game.level}</b></div>
      </section>

      <div className="board-wrap">
        <div className="board" role="grid" aria-label="Reactor grid">{cells}</div>
        {game.paused && !game.gameOver && (
          <div className="overlay"><h2>PAUSED</h2></div>
        )}
        {game.gameOver && (
          <div className="overlay" role="dialog" aria-label="Game over">
            <h2>GAME OVER</h2>
            <p>Final score <b>{game.score}</b></p>
            <button className="btn primary" onClick={() => act('restart')}>Restart</button>
          </div>
        )}
      </div>

      <section className="controls">
        <div className="dpad">
          {dpad('Up', '▲', 0, -1, 'up')}
          {dpad('Left', '◀', -1, 0, 'left')}
          {dpad('Right', '▶', 1, 0, 'right')}
          {dpad('Down', '▼', 0, 1, 'down')}
        </div>
        <div className="actions">
          <button className="btn primary" aria-label="Pulse" disabled={game.energy < 3} onClick={() => act('pulse')}>Pulse</button>
          <button className="btn" aria-label={game.paused ? 'Resume' : 'Pause'} onClick={() => act('pause')} disabled={game.gameOver}>
            {game.paused ? 'Resume' : 'Pause'}
          </button>
          <button className="btn" aria-label="Restart" onClick={() => act('restart')}>Restart</button>
        </div>
      </section>
      <p className="hint">Arrows/WASD move · Space pulse (3 energy) · P pause · R restart</p>
    </main>
  );
}

export function Broken( {
