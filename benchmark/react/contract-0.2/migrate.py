"""Check that the acl 0.2 Pulse Warden contracts decide exactly like the 0.1 ones.

usage: python3 contract-0.2/migrate.py [FUZZ_CASES]
Runs every committed record, the proof fixtures and seeded malformed proposals (the same
generator as baselines/compare.py) under 0.1 and 0.2, and compares status, trace and result
digest. Writes contract-0.2/migration.json.
"""
import json
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
BENCH = HERE.parent
sys.path.insert(0, str(BENCH / "baselines"))
from compare import committed_cases, fuzz_cases  # noqa: E402

ACL = BENCH.parents[1] / "target/debug/acl"
TMP = Path(tempfile.mkdtemp(prefix="acl-migrate-"))


def receipt(contract, inp, proposals):
    (TMP / "i.json").write_text(json.dumps(inp))
    (TMP / "p.json").write_text(json.dumps(proposals))
    proc = subprocess.run([ACL, "run", contract, TMP / "i.json", TMP / "p.json"], capture_output=True, text=True)
    if proc.returncode == 2:
        return {"error": proc.stderr.strip()}
    r = json.loads(proc.stdout)["receipt"]
    return {k: r[k] for k in ("status", "trace", "calls", "result_sha256")}


def main():
    fuzz = int(sys.argv[1]) if len(sys.argv) > 1 else 200
    rows, groups = [], {}
    for source in (committed_cases(), fuzz_cases(fuzz)):
        for name, version, inp, proposals in source:
            old = receipt(BENCH / "contract" / f"{version}.acl", inp, proposals)
            new = receipt(HERE / f"{version}.acl", inp, proposals)
            same = old == new
            rows.append({"case": name, "version": version, "same": same, **({} if same else {"v0.1": old, "v0.2": new})})
            g = groups.setdefault(name.split(":")[0], {"decisions": 0, "identical": 0})
            g["decisions"] += 1
            g["identical"] += same
    (HERE / "migration.json").write_text(json.dumps({"groups": groups, "differences": [r for r in rows if not r["same"]]}, indent=1))
    print(json.dumps(groups, indent=1))


if __name__ == "__main__":
    main()
