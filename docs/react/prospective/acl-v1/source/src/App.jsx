import { useEffect, useReducer, useRef, useState } from 'react';
import { SIZE, WardenGame } from './game.js';

const KEYS = {
  ArrowUp: [0, -1], w: [0, -1], W: [0, -1],
  ArrowDown: [0, 1], s: [0, 1], S: [0, 1],
  ArrowLeft: [-1, 0], a: [-1, 0], A: [-1, 0],
  ArrowRight: [1, 0], d: [1, 0], D: [1, 0],
};

export default function App() {
  const ref = useRef(null);
  if (!ref.current) ref.current = new WardenGame({ seed: 7 });
  const g = ref.current;
  const [, bump] = useReducer((n) => n + 1, 0);
  const [flash, setFlash] = useState(0);

  const act = (fn) => {
    fn(g);
    bump();
  };
  const doPulse = () => {
    const before = g.energy;
    g.pulse();
    if (g.energy !== before) setFlash((f) => f + 1);
    bump();
  };

  useEffect(() => {
    const id = setInterval(() => {
      ref.current.step();
      bump();
    }, 250);
    return () => clearInterval(id);
  }, []);

  useEffect(() => {
    const onKey = (e) => {
      const m = KEYS[e.key];
      if (m) {
        e.preventDefault();
        ref.current.move(m[0], m[1]);
      } else if (e.key === ' ' || e.code === 'Space') {
        e.preventDefault();
        const game = ref.current;
        const before = game.energy;
        game.pulse();
        if (game.energy !== before) setFlash((f) => f + 1);
      } else if (e.key === 'p' || e.key === 'P') ref.current.togglePause();
      else if (e.key === 'r' || e.key === 'R') ref.current.restart();
      else return;
      bump();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  const cells = [];
  for (let y = 0; y < SIZE; y++) {
    for (let x = 0; x < SIZE; x++) {
      const isP = g.player.x === x && g.player.y === y;
      const n = g.enemies.filter((e) => e.x === x && e.y === y).length;
      const near = Math.max(Math.abs(x - g.player.x), Math.abs(y - g.player.y)) <= 1;
      let cls = 'cell';
      if (near) cls += ' near';
      if (flash > 0 && near) cls += ' zap';
      if (n) cls += ' spark';
      if (isP) cls += ' warden';
      cells.push(
        <div key={`${x}-${y}-${near ? flash : 0}`} className={cls}>
          {isP ? '◆' : n ? '✶' : ''}
        </div>
      );
    }
  }

  return (
    <main className="app">
      <h1>PULSE WARDEN</h1>
      <section className="hud" aria-label="Status">
        <div>HP <b>{g.hp}</b></div>
        <div>Energy <b>{g.energy}</b></div>
        <div>Score <b>{g.score}</b></div>
        <div>Level <b>{g.level}</b></div>
      </section>
      <div className="board-wrap">
        <div className="board" role="grid" aria-label="Reactor grid">{cells}</div>
        {g.paused && !g.gameOver && <div className="overlay">PAUSED</div>}
        {g.gameOver && (
          <div className="overlay over" role="alertdialog" aria-label="Game over">
            <h2>GAME OVER</h2>
            <p>Final score: {g.score}</p>
            <button onClick={() => { setFlash(0); act((x) => x.restart()); }}>Restart</button>
          </div>
        )}
      </div>
      <div className="controls">
        <button aria-label="Up" className="up" onClick={() => act((x) => x.move(0, -1))}>▲</button>
        <button aria-label="Left" className="left" onClick={() => act((x) => x.move(-1, 0))}>◀</button>
        <button aria-label="Pulse" className="pulse" onClick={doPulse}>Pulse</button>
        <button aria-label="Right" className="right" onClick={() => act((x) => x.move(1, 0))}>▶</button>
        <button aria-label="Down" className="down" onClick={() => act((x) => x.move(0, 1))}>▼</button>
      </div>
      <div className="row">
        <button aria-label={g.paused ? 'Resume' : 'Pause'} onClick={() => act((x) => x.togglePause())}>
          {g.paused ? 'Resume' : 'Pause'}
        </button>
        <button aria-label="Restart" onClick={() => { setFlash(0); act((x) => x.restart()); }}>Restart</button>
      </div>
      <p className="hint">Arrows/WASD move · Space pulse (3 energy) · P pause · R restart</p>
    </main>
  );
}
