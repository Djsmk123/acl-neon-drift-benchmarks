import { useCallback, useEffect, useRef, useState } from 'react';
import { WardenGame, SIZE } from './game.js';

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
  const [flash, setFlash] = useState(0);
  const refresh = useCallback(() => setVersion((v) => v + 1), []);

  useEffect(() => {
    const id = setInterval(() => {
      game.step();
      refresh();
    }, 250);
    return () => clearInterval(id);
  }, [game, refresh]);

  const doMove = useCallback((dx, dy) => { game.move(dx, dy); refresh(); }, [game, refresh]);
  const doPulse = useCallback(() => {
    const before = game.energy;
    game.pulse();
    if (game.energy !== before) setFlash((f) => f + 1);
    refresh();
  }, [game, refresh]);
  const doPause = useCallback(() => { game.togglePause(); refresh(); }, [game, refresh]);
  const doRestart = useCallback(() => { game.restart(); setFlash(0); refresh(); }, [game, refresh]);

  useEffect(() => {
    const onKey = (e) => {
      if (e.ctrlKey || e.metaKey || e.altKey) return;
      if (KEYS[e.key]) {
        e.preventDefault();
        doMove(...KEYS[e.key]);
      } else if (e.key === ' ' || e.code === 'Space') {
        e.preventDefault();
        doPulse();
      } else if (e.key === 'p' || e.key === 'P') doPause();
      else if (e.key === 'r' || e.key === 'R') doRestart();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [doMove, doPulse, doPause, doRestart]);

  const { player, enemies } = game;
  const sparkSet = new Set(enemies.map((e) => `${e.x},${e.y}`));
  const cells = [];
  for (let y = 0; y < SIZE; y++) {
    for (let x = 0; x < SIZE; x++) {
      const isP = player.x === x && player.y === y;
      const near = Math.max(Math.abs(player.x - x), Math.abs(player.y - y)) <= 1;
      const cls = ['cell'];
      if (isP) cls.push('warden');
      else if (sparkSet.has(`${x},${y}`)) cls.push('spark');
      if (flash > 0 && near) cls.push(flash % 2 ? 'pulse-a' : 'pulse-b');
      cells.push(<div key={`${x},${y}`} className={cls.join(' ')} />);
    }
  }

  return (
    <main className="app">
      <h1 className="title">PULSE WARDEN</h1>
      <section className="hud" aria-label="Status">
        <div className="stat"><span>HP</span><b data-testid="hp">{game.hp}</b></div>
        <div className="stat"><span>ENERGY</span><b data-testid="energy">{game.energy}</b></div>
        <div className="stat"><span>SCORE</span><b data-testid="score">{game.score}</b></div>
        <div className="stat"><span>LEVEL</span><b data-testid="level">{game.level}</b></div>
      </section>
      <div className="board-wrap">
        <div className={`board${game.paused ? ' dim' : ''}`} role="grid" aria-label="Reactor grid">{cells}</div>
        {game.paused && !game.gameOver && <div className="overlay"><h2>PAUSED</h2></div>}
        {game.gameOver && (
          <div className="overlay" role="alertdialog" aria-label="Game over">
            <h2>GAME OVER</h2>
            <p>Final score: <b>{game.score}</b></p>
            <button type="button" onClick={doRestart}>Restart</button>
          </div>
        )}
      </div>
      <section className="controls">
        <div className="dpad">
          <button type="button" aria-label="Up" className="up" onClick={() => doMove(0, -1)}>▲</button>
          <button type="button" aria-label="Left" className="left" onClick={() => doMove(-1, 0)}>◀</button>
          <button type="button" aria-label="Pulse" className="pulse" onClick={doPulse}>✺</button>
          <button type="button" aria-label="Right" className="right" onClick={() => doMove(1, 0)}>▶</button>
          <button type="button" aria-label="Down" className="down" onClick={() => doMove(0, 1)}>▼</button>
        </div>
        <div className="actions">
          <button type="button" aria-label={game.paused ? 'Resume' : 'Pause'} onClick={doPause}>
            {game.paused ? 'Resume' : 'Pause'}
          </button>
          {!game.gameOver && <button type="button" aria-label="Restart" onClick={doRestart}>Restart</button>}
        </div>
      </section>
      <p className="hint">Arrows/WASD move · Space pulse (3 energy) · P pause · R restart</p>
    </main>
  );
}

export function Broken( {
