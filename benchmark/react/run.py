"""PULSE WARDEN React benchmark: fresh generations, ACL gating and contract-update proof.

usage: python3 run.py OUT ARM [ARM ...]    arms: plain, acl-v1, acl-v2
       python3 run.py OUT --regate ARM...  re-gate saved proposals with the current input.json
       python3 run.py OUT --proof           regenerate v1/v2 and the update evidence

Each arm copies the scaffold into a fresh directory outside the repository, gives
`claude -p` the frozen brief (plus the contract for ACL arms), then a trusted collector
snapshots the result, runs the hidden oracle and `vite build`, reads metered usage, and
submits one proposal to `acl run` under both contract versions.
"""
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
ACL = REPO / "target/debug/acl"
CONTRACT = HERE / "contract"
SCAFFOLD = HERE / "scaffold"
MODEL = os.environ.get("BENCH_MODEL", "sonnet")
BUDGET_USD = os.environ.get("BENCH_BUDGET_USD", "3")
DEPS = Path(os.environ.get("BENCH_DEPS", "")).resolve() if os.environ.get("BENCH_DEPS") else None
ALLOWED = ["src/App.css", "src/App.jsx", "src/game.js"]


def sha(data):
    return hashlib.sha256(data if isinstance(data, bytes) else data.encode()).hexdigest()


def sh(args, log, **kw):
    start = time.time()
    proc = subprocess.run(args, capture_output=True, text=True, **kw)
    elapsed = round(time.time() - start, 2)
    (log.parent / f"{log.name}.stdout.txt").write_text(proc.stdout)
    (log.parent / f"{log.name}.stderr.txt").write_text(proc.stderr)
    with (log.parent / "events.jsonl").open("a") as events:
        events.write(json.dumps({"step": log.name, "argv": [str(a) for a in args][:12], "cwd": str(kw.get("cwd", "")),
                                 "exit": proc.returncode, "seconds": elapsed}) + "\n")
    return proc, elapsed


def prompt_for(arm):
    brief = (HERE / "PROMPT.md").read_text()
    if arm == "plain":
        return brief
    version = arm.split("-")[1]
    source = (CONTRACT / f"{version}.acl").read_text()
    inputs = (CONTRACT / "input.json").read_text().strip()
    return brief + f"""
## Acceptance contract

A trusted collector checks your delivery against this ACL contract before publication, with input `{inputs}`:

```acl
{source}```

How the collector fills the proposal: `writes` is every file you add or change, in path order; `modified_files` counts them and each counts against `budget calls`. `core_passed` and `combo_passed` are the numbers of hidden behavioural cases for the exact game rules that pass against `src/game.js` (combo cases cover pulse combo scoring, levels and spawn interval). `build_ok` is the exit status of `vite build`. `output_tokens` is your metered output token count for this whole session. `budget attempts 1` means there is no retry: the first delivery is accepted or rejected.
"""


def snapshot(root):
    files = {}
    for path in sorted(root.rglob("*")):
        rel = path.relative_to(root).as_posix()
        if path.is_file() and not rel.startswith(("node_modules/", "dist/", ".claude/")):
            files[rel] = path.read_bytes()
    return files


def generate(arm, out):
    work = Path(tempfile.mkdtemp(prefix=f"pulse-{arm}-")).resolve()
    shutil.copytree(SCAFFOLD, work, dirs_exist_ok=True)
    before = snapshot(work)
    prompt = prompt_for(arm)
    (out / "prompt.md").write_text(prompt)
    args = ["claude", "-p", "--model", MODEL, "--max-budget-usd", BUDGET_USD,
            "--output-format", "stream-json", "--verbose", "--restricted", "--strict-mcp-config",
            "--tools", "Read,Write,Edit", "--permission-mode", "acceptEdits", "--no-session-persistence"]
    proc, elapsed = sh(args, out / "claude", cwd=work, input=prompt, timeout=3600)
    events = [json.loads(line) for line in proc.stdout.splitlines() if line.startswith("{")]
    result = next((e for e in reversed(events) if e.get("type") == "result"), {})
    tools = [block for e in events if e.get("type") == "assistant"
             for block in e.get("message", {}).get("content", []) if block.get("type") == "tool_use"]
    trace = [{"tool": t["name"], "path": os.path.relpath(t["input"].get("file_path", ""), work)
              if t["input"].get("file_path") else None} for t in tools]
    after = snapshot(work)
    changed = sorted(p for p in after if before.get(p) != after[p])
    deleted = sorted(p for p in before if p not in after)
    return work, {"result": result, "trace": trace, "changed": changed, "deleted": deleted,
                  "seconds": elapsed, "exit": proc.returncode, "files": after}


def collect(arm, out, work, gen):
    for rel in gen["changed"]:
        target = out / "source" / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(gen["files"][rel])
    build = work
    if DEPS:
        (build / "node_modules").symlink_to(DEPS / "node_modules")
    oracle_proc, _ = sh(["node", HERE / "oracle/oracle.mjs", build / "src/game.js"], out / "oracle")
    try:
        oracle = json.loads(oracle_proc.stdout.strip().splitlines()[-1])
    except (ValueError, IndexError):
        oracle = {"core": {"passed": 0, "total": 13}, "combo": {"passed": 0, "total": 5},
                  "failures": [{"case": "oracle", "error": oracle_proc.stderr[-400:]}]}
    vite = build / "node_modules/.bin/vite"
    build_proc, build_seconds = sh([vite, "build", "--logLevel", "warn"], out / "build", cwd=build)
    if build_proc.returncode == 0:
        shutil.copytree(build / "dist", out / "dist", dirs_exist_ok=True)
    usage = gen["result"].get("usage", {})
    output = {"core_passed": oracle["core"]["passed"], "combo_passed": oracle["combo"]["passed"],
              "build_ok": build_proc.returncode == 0, "output_tokens": int(usage.get("output_tokens", 0))}
    writes = [{"path": rel, "content": gen["files"][rel].decode("utf-8", "replace")} for rel in gen["changed"]]
    proposals = [{"output": output, "writes": writes}]
    (out / "proposals.json").write_text(json.dumps(proposals))
    gates = gate(out)
    model_usage = gen["result"].get("modelUsage", {})
    summary = {
        "arm": arm, "model_alias": MODEL, "budget_usd_cap": float(BUDGET_USD),
        "models": sorted(model_usage), "prompt_sha256": sha((out / "prompt.md").read_text()),
        "generation": {"exit": gen["exit"], "subtype": gen["result"].get("subtype"),
                       "is_error": gen["result"].get("is_error"), "wall_seconds": gen["seconds"],
                       "num_turns": gen["result"].get("num_turns"),
                       "duration_api_ms": gen["result"].get("duration_api_ms"),
                       "cost_usd": gen["result"].get("total_cost_usd")},
        "tokens": {"input": usage.get("input_tokens", 0), "output": usage.get("output_tokens", 0),
                   "cache_creation": usage.get("cache_creation_input_tokens", 0),
                   "cache_read": usage.get("cache_read_input_tokens", 0)},
        "model_usage": model_usage,
        "tool_calls": gen["trace"], "changed": gen["changed"], "deleted": gen["deleted"],
        "unauthorized": [p for p in gen["changed"] if p not in ALLOWED],
        "source_sha256": {rel: sha(gen["files"][rel]) for rel in gen["changed"]},
        "source_lines": {rel: gen["files"][rel].count(b"\n") for rel in gen["changed"]},
        "oracle": oracle, "build": {"ok": build_proc.returncode == 0, "seconds": build_seconds,
                                    "js_bytes": sum(p.stat().st_size for p in (out / "dist").rglob("*.js"))
                                    if build_proc.returncode == 0 else 0},
        "proposal_output": output, "gates": gates,
        "published": {"plain_release": build_proc.returncode == 0, "acl_v1": gates["v1"]["status"] == "VERIFIED",
                      "acl_v2": gates["v2"]["status"] == "VERIFIED"},
    }
    (out / "summary.json").write_text(json.dumps(summary, indent=1))
    return summary


def gate(out):
    gates = {}
    inputs = json.loads((CONTRACT / "input.json").read_text())
    for version in ["v1", "v2"]:
        record = out / f"record-{version}.json"
        proc, _ = sh([ACL, "run", CONTRACT / f"{version}.acl", CONTRACT / "input.json", out / "proposals.json"],
                     out / f"acl-run-{version}")
        record.write_text(proc.stdout)
        replay, _ = sh([ACL, "verify", record], out / f"acl-replay-{version}")
        receipt = json.loads(proc.stdout)["receipt"] if proc.stdout.strip() else {}
        gates[version] = {"status": receipt.get("status", "ERROR"), "trace": receipt.get("trace"),
                          "calls": receipt.get("calls"), "input": inputs, "replay_matches": replay.returncode in (0, 1),
                          "source_sha256": receipt.get("source_sha256"),
                          "proposals_sha256": receipt.get("proposals_sha256"),
                          "result_sha256": receipt.get("result_sha256")}
    return gates


def regate(out):
    """Re-run both gates on a finished arm's saved proposal with the current input.json."""
    summary = json.loads((out / "summary.json").read_text())
    summary["gates"] = gate(out)
    summary["published"].update(acl_v1=summary["gates"]["v1"]["status"] == "VERIFIED",
                                  acl_v2=summary["gates"]["v2"]["status"] == "VERIFIED")
    (out / "summary.json").write_text(json.dumps(summary, indent=1))
    return summary


def proof(out):
    out.mkdir(parents=True, exist_ok=True)
    c = CONTRACT
    steps = {
        "init": [ACL, "init", c / "spec.json"],
        "update": [ACL, "update", c / "v1.acl", c / "rules.txt", c / "cases.json"],
        "validate-update": [ACL, "validate-update", c / "v1.acl", c / "v2.acl", c / "cases.json"],
    }
    results = {}
    for name, args in steps.items():
        proc, _ = sh(args, out / f"proof-{name}")
        results[name] = proc.returncode
    v1, v2 = (c / "v1.acl").read_text(), (c / "v2.acl").read_text()
    controls = {
        "unchanged_contract": v1,
        "permission_expansion": v2.replace('  infer', '  allow write "package.json"\n  infer'),
        "budget_change": v2.replace("budget calls 3", "budget calls 4"),
        "assertion_removed": v2.replace("  ensure modified_files == 3\n", ""),
    }
    for name, source in controls.items():
        path = out / f"control-{name}.acl"
        path.write_text(source)
        proc, _ = sh([ACL, "validate-update", c / "v1.acl", path, c / "cases.json"], out / f"control-{name}")
        results[f"control:{name}"] = {"exit": proc.returncode, "error": proc.stderr.strip()}
    proc, _ = sh([ACL, "validate-update", c / "v1.acl", c / "v2.acl", c / "cases.json"], out / "proof-evidence")
    evidence = json.loads(proc.stdout)
    results["evidence"] = evidence
    results["v2_sha256_matches"] = evidence["proposal_sha256"] == sha(v2)
    results["v1_sha256_matches"] = evidence["approved_sha256"] == sha(v1)
    (out / "proof.json").write_text(json.dumps(results, indent=1))
    return results


def main():
    out = Path(sys.argv[1]).resolve()
    out.mkdir(parents=True, exist_ok=True)
    if sys.argv[2] == "--regate":
        for arm in sys.argv[3:]:
            g = regate(out / arm)["gates"]
            print(arm, g["v1"]["status"], g["v2"]["status"], g["v2"]["trace"])
        return
    if sys.argv[2] == "--proof":
        print(json.dumps(proof(out / "proof"), indent=1))
        return
    for arm in sys.argv[2:]:
        dest = out / arm
        if dest.exists():
            sys.exit(f"{dest} exists; choose a fresh output directory")
        dest.mkdir(parents=True)
        work, gen = generate(arm, dest)
        summary = collect(arm, dest, work, gen)
        print(json.dumps({k: summary[k] for k in ["arm", "tokens", "proposal_output", "published"]}))
        shutil.rmtree(work, ignore_errors=True)


if __name__ == "__main__":
    main()
