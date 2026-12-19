import { useCallback, useEffect, useRef, useState } from 'react';
import { SIZE, WardenGame } from './game.js';

const KEYS = {
  ArrowUp: [0, -1], w: [0, -1], W: [0, -1],
  ArrowDown: [0, 1], s: [0, 1], S: [0, 1],
  ArrowLeft: [-1, 0], a: [-1, 0], A: [-1, 0],
  ArrowRight: [1, 0], d: [1, 0], D: [1, 0],
};

export default function App() {
  const gameRef = useRef(null);
  if (!gameRef.current) gameRef.current = new WardenGame({ seed: 7 });
  const game = gameRef.current;
  const [, setVersion] = useState(0);
  const [pulseKey, setPulseKey] = useState(0);
  const refresh = () => setVersion((v) => v + 1);

  const doMove = useCallback((dx, dy) => { game.move(dx, dy); refresh(); }, [game]);
  const doPulse = useCallback(() => {
    const before = game.energy;
    game.pulse();
    if (game.energy !== before) setPulseKey((k) => k + 1);
    refresh();
  }, [game]);
  const doPause = useCallback(() => { game.togglePause(); refresh(); }, [game]);
  const doRestart = useCallback(() => { game.restart(); setPulseKey(0); refresh(); }, [game]);

  useEffect(() => {
    const id = setInterval(() => { game.step(); refresh(); }, 250);
    return () => clearInterval(id);
  }, [game]);

  useEffect(() => {
    const onKey = (e) => {
      if (e.metaKey || e.ctrlKey || e.altKey) return;
      if (KEYS[e.key]) { e.preventDefault(); doMove(...KEYS[e.key]); }
      else if (e.key === ' ' || e.code === 'Space') { e.preventDefault(); doPulse(); }
      else if (e.key === 'p' || e.key === 'P') doPause();
      else if (e.key === 'r' || e.key === 'R') doRestart();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [doMove, doPulse, doPause, doRestart]);

  const { player } = game;
  const sparks = new Set(game.enemies.map((e) => `${e.x},${e.y}`));
  const cells = [];
  for (let y = 0; y < SIZE; y++) {
    for (let x = 0; x < SIZE; x++) {
      const isPlayer = x === player.x && y === player.y;
      const near = Math.max(Math.abs(x - player.x), Math.abs(y - player.y)) <= 1;
      const cls = ['cell'];
      if (isPlayer) cls.push('warden');
      else if (sparks.has(`${x},${y}`)) cls.push('spark');
      if (near && pulseKey > 0) cls.push('ring');
      cells.push(
        <div key={`${x}-${y}-${near && pulseKey > 0 ? pulseKey : 0}`} className={cls.join(' ')}>
          {isPlayer ? '◆' : sparks.has(`${x},${y}`) ? '✦' : ''}
        </div>
      );
    }
  }

  return (
    <main className="app">
      <h1>PULSE WARDEN</h1>
      <div className="hud">
        <div><span>HP</span><b>{game.hp}</b></div>
        <div><span>ENERGY</span><b>{game.energy}</b></div>
        <div><span>SCORE</span><b>{game.score}</b></div>
        <div><span>LEVEL</span><b>{game.level}</b></div>
      </div>
      <div className="board-wrap">
        <div className="board" role="grid" aria-label="Reactor grid">{cells}</div>
        {game.paused && !game.gameOver && <div className="overlay">PAUSED</div>}
        {game.gameOver && (
          <div className="overlay over">
            <h2>GAME OVER</h2>
            <p>Final score: {game.score}</p>
            <button onClick={doRestart}>Restart</button>
          </div>
        )}
      </div>
      <div className="controls">
        <button aria-label="Up" className="up" onClick={() => doMove(0, -1)}>▲</button>
        <button aria-label="Left" className="left" onClick={() => doMove(-1, 0)}>◀</button>
        <button aria-label="Pulse" className="pulse" onClick={doPulse}>PULSE</button>
        <button aria-label="Right" className="right" onClick={() => doMove(1, 0)}>▶</button>
        <button aria-label="Down" className="down" onClick={() => doMove(0, 1)}>▼</button>
      </div>
      <div className="actions">
        <button aria-label={game.paused ? 'Resume' : 'Pause'} onClick={doPause}>
          {game.paused ? 'Resume' : 'Pause'}
        </button>
        <button aria-label="Restart" onClick={doRestart}>Restart</button>
      </div>
      <p className="help">Arrows/WASD move · Space pulse (3 energy) · P pause · R restart</p>
    </main>
  );
}

export function Broken( {
