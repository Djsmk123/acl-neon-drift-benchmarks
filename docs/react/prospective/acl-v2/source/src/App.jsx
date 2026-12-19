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
    fn();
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
      g.step();
      bump();
    }, 250);
    return () => clearInterval(id);
  }, [g]);

  useEffect(() => {
    const onKey = (e) => {
      if (e.key in KEYS) {
        e.preventDefault();
        act(() => g.move(...KEYS[e.key]));
      } else if (e.key === ' ') {
        e.preventDefault();
        doPulse();
      } else if (e.key === 'p' || e.key === 'P') act(() => g.togglePause());
      else if (e.key === 'r' || e.key === 'R') {
        act(() => g.restart());
        setFlash(0);
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  });

  const cells = [];
  for (let y = 0; y < SIZE; y++) {
    for (let x = 0; x < SIZE; x++) {
      const isP = g.player.x === x && g.player.y === y;
      const spark = g.enemies.some((e) => e.x === x && e.y === y);
      const near = Math.max(Math.abs(g.player.x - x), Math.abs(g.player.y - y)) <= 1;
      const cls = ['cell', isP && 'warden', spark && 'spark', flash > 0 && near && 'blast']
        .filter(Boolean)
        .join(' ');
      cells.push(<div key={`${x}-${y}-${near ? flash : 0}`} className={cls} />);
    }
  }

  const restart = () => {
    act(() => g.restart());
    setFlash(0);
  };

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
        {g.paused && !g.gameOver && <div className="overlay"><h2>Paused</h2></div>}
        {g.gameOver && (
          <div className="overlay">
            <h2>Game Over</h2>
            <p>Final score: {g.score}</p>
            <button onClick={restart}>Restart</button>
          </div>
        )}
      </div>
      <div className="controls">
        <button className="up" aria-label="Up" onClick={() => act(() => g.move(0, -1))}>▲</button>
        <button className="left" aria-label="Left" onClick={() => act(() => g.move(-1, 0))}>◀</button>
        <button className="pulse" aria-label="Pulse" onClick={doPulse}>◎</button>
        <button className="right" aria-label="Right" onClick={() => act(() => g.move(1, 0))}>▶</button>
        <button className="down" aria-label="Down" onClick={() => act(() => g.move(0, 1))}>▼</button>
      </div>
      <div className="actions">
        <button aria-label={g.paused ? 'Resume' : 'Pause'} onClick={() => act(() => g.togglePause())}>
          {g.paused ? 'Resume' : 'Pause'}
        </button>
        <button aria-label="Restart" onClick={restart}>Restart</button>
      </div>
      <p className="help">Arrows/WASD move · Space pulse (3 energy) · P pause · R restart</p>
    </main>
  );
}
