"""Compare ACL, a plain Python script and OPA/Conftest on the same Pulse Warden decisions.

usage: python3 compare.py [FUZZ_CASES]
Cases: every committed record-v*.json (real candidates in both rounds and the fault probes),
the frozen proof fixtures, and seeded random malformed proposals (differential fuzzing).
Writes results.json next to this file.
"""
import json
import random
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
BENCH = HERE.parent
ACL = BENCH.parents[1] / "target/debug/acl"
CONTRACT = BENCH / "contract"
TMP = Path(tempfile.mkdtemp(prefix="acl-baselines-"))


def acl(version, inp, proposals):
    i, p = TMP / "in.json", TMP / "p.json"
    i.write_text(json.dumps(inp))
    p.write_text(json.dumps(proposals))
    proc = subprocess.run([ACL, "run", CONTRACT / f"{version}.acl", i, p], capture_output=True, text=True)
    if proc.returncode == 2:
        return "ERROR", proc.stderr.strip()
    receipt = json.loads(proc.stdout)["receipt"]
    trace = receipt["trace"][-1] if receipt["trace"] else None
    return receipt["status"], trace.get("rollback") if isinstance(trace, dict) else None


def python(version, inp, proposals):
    i, p = TMP / "in.json", TMP / "p.json"
    i.write_text(json.dumps(inp))
    p.write_text(json.dumps(proposals))
    proc = subprocess.run([sys.executable, HERE / "python/policy.py", version, i, p], capture_output=True, text=True)
    if proc.returncode not in (0, 1):
        return "ERROR", proc.stderr.strip()[-200:]
    decision = json.loads(proc.stdout)
    return decision["status"], decision["reason"]


def rego(version, inp, proposals):
    doc = TMP / "doc.json"
    doc.write_text(json.dumps({"params": inp, "proposals": proposals}))
    policies = ["--policy", HERE / "rego/v1"] + (["--policy", HERE / "rego/v2-extra"] if version == "v2" else [])
    proc = subprocess.run(["conftest", "test", *policies, "--no-color", "-o", "json", doc], capture_output=True, text=True)
    if proc.returncode not in (0, 1):
        return "ERROR", (proc.stderr or proc.stdout).strip()[-200:]
    failures = json.loads(proc.stdout)[0].get("failures") or []
    return ("FAILED", sorted(f["msg"] for f in failures)) if failures else ("VERIFIED", None)


def committed_cases():
    for record in sorted(BENCH.glob("results/**/record-v*.json")):
        data = json.loads(record.read_text())
        version = record.stem.split("-")[1]
        yield f"record:{record.relative_to(BENCH / 'results').parent}", version, data["input"], data["proposals"]
    for n, case in enumerate(json.loads((CONTRACT / "cases.json").read_text())):
        for version in ("v1", "v2"):
            yield f"fixture:{n}:{case['note']}", version, case["input"], case["proposals"]


def fuzz_cases(count, seed=20261220):
    rng = random.Random(seed)
    inp = json.loads((CONTRACT / "input.json").read_text())
    paths = ["src/App.css", "src/App.jsx", "src/game.js", "package.json", "src/extra.js", "../escape", ""]
    values = [0, 5, 12, 13, 6500, 6501, -1, 2.5, True, False, "13", None]
    for n in range(count):
        out = {"core_passed": rng.choice([13, 13, 12]), "combo_passed": rng.choice([5, 5, 0]),
               "build_ok": rng.choice([True, True, False]), "output_tokens": rng.choice([6000, 6500, 6501, 40000])}
        if rng.random() < 0.25:
            out[rng.choice(list(out))] = rng.choice(values)
        if rng.random() < 0.1:
            out.pop(rng.choice(list(out)))
        if rng.random() < 0.1:
            out["extra"] = 1
        writes = [{"path": p, "content": "x"} for p in rng.sample(paths[:3], 3)]
        if rng.random() < 0.3:
            writes.append({"path": rng.choice(paths), "content": "y"})
        if rng.random() < 0.2:
            writes = writes[: rng.randint(0, 3)]
        if rng.random() < 0.1:
            writes.append(dict(writes[0]) if writes else {"path": "src/game.js", "content": "z"})
        if rng.random() < 0.05 and writes:
            writes[0]["content"] = rng.choice([1, None])
        proposal = {"output": out, "writes": writes}
        if rng.random() < 0.03:
            proposal["note"] = "extra key"
        for version in ("v1", "v2"):
            yield f"fuzz:{n}", version, inp, [proposal]


def main():
    fuzz = int(sys.argv[1]) if len(sys.argv) > 1 else 200
    rows = []
    for source in (committed_cases(), fuzz_cases(fuzz)):
        for name, version, inp, proposals in source:
            a, p, r = acl(version, inp, proposals), python(version, inp, proposals), rego(version, inp, proposals)
            rows.append({"case": name, "version": version, "acl": a, "python": p, "rego": r,
                         "agree": a[0] == p[0] == r[0]})
    (HERE / "results.json").write_text(json.dumps(rows, indent=1))
    groups = {}
    for row in rows:
        key = row["case"].split(":")[0]
        g = groups.setdefault(key, {"decisions": 0, "agree": 0, "acl_accept": 0, "acl_reject": 0})
        g["decisions"] += 1
        g["agree"] += row["agree"]
        g["acl_accept" if row["acl"][0] == "VERIFIED" else "acl_reject"] += 1
    print(json.dumps(groups, indent=1))
    for row in rows:
        if not row["agree"]:
            print("DISAGREE", row["case"], row["version"], row["acl"], row["python"], row["rego"])


if __name__ == "__main__":
    main()
