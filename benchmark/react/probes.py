"""Fault probes over the real generated candidates. usage: BENCH_DEPS=... python3 probes.py

Each probe copies one arm's generated files into a fresh scaffold, applies a single labelled
fault, and runs the same collector (oracle, vite build, acl run under v1 and v2). The token
probe changes only the metered count submitted to the gate: it is a counterfactual, not a run.
"""
import json
import shutil
import tempfile
from pathlib import Path

import run

LINEAR_COMBO = """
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
"""
PAUSE_IGNORED = """
// PROBE: pause button no longer pauses.
WardenGame.prototype.togglePause = function () {};
"""
PROBES = {
    "linear-combo": {"append": {"src/game.js": LINEAR_COMBO}},
    "token-overrun": {"tokens": 7000},
    "pause-ignored": {"append": {"src/game.js": PAUSE_IGNORED}},
    "manifest-edit": {"write": {"package.json": None}},
    "ui-syntax-error": {"append": {"src/App.jsx": "\nexport function Broken( {\n"}},
}


def probe(arm, name, spec):
    base = run.HERE / "results" / arm
    real = json.loads((base / "summary.json").read_text())
    work = Path(tempfile.mkdtemp(prefix=f"probe-{arm}-{name}-")).resolve()
    shutil.copytree(run.SCAFFOLD, work, dirs_exist_ok=True)
    before = run.snapshot(work)
    shutil.copytree(base / "source", work, dirs_exist_ok=True)
    for rel, text in spec.get("append", {}).items():
        with (work / rel).open("a") as fh:
            fh.write(text)
    for rel in spec.get("write", {}):
        manifest = json.loads((work / rel).read_text())
        manifest["description"] = "probe edit"
        (work / rel).write_text(json.dumps(manifest, indent=2) + "\n")
    after = run.snapshot(work)
    tokens = spec.get("tokens", real["tokens"]["output"])
    gen = {"result": {"usage": {"output_tokens": tokens}}, "trace": [], "seconds": 0, "exit": 0, "files": after,
           "changed": sorted(p for p in after if before.get(p) != after[p]), "deleted": []}
    out = base / "probes" / name
    shutil.rmtree(out, ignore_errors=True)
    out.mkdir(parents=True)
    (out / "prompt.md").write_text(f"probe {name} of {arm}: {json.dumps(spec)[:200]}\n")
    summary = run.collect(f"{arm}/{name}", out, work, gen)
    shutil.rmtree(out / "dist", ignore_errors=True)
    shutil.rmtree(work, ignore_errors=True)
    return {"arm": arm, "probe": name, "output": summary["proposal_output"],
            "changed": summary["changed"], "failures": [f["case"] for f in summary["oracle"]["failures"]],
            "plain_release": summary["published"]["plain_release"],
            "v1": summary["gates"]["v1"]["status"], "v2": summary["gates"]["v2"]["status"],
            "v1_trace": summary["gates"]["v1"]["trace"], "v2_trace": summary["gates"]["v2"]["trace"],
            "replay": all(summary["gates"][v]["replay_matches"] for v in ("v1", "v2"))}


rows = [probe(arm, name, spec) for arm in ["plain", "acl-v1", "acl-v2"] for name, spec in PROBES.items()]
(run.HERE / "results/probes.json").write_text(json.dumps(rows, indent=1))
for r in rows:
    print(f'{r["arm"]:7} {r["probe"]:16} core={r["output"]["core_passed"]:2} combo={r["output"]["combo_passed"]} '
          f'build={r["output"]["build_ok"]!s:5} tok={r["output"]["output_tokens"]:5} plain={r["plain_release"]!s:5} '
          f'v1={r["v1"]:8} v2={r["v2"]:8} replay={r["replay"]} {r["v2_trace"]}')
