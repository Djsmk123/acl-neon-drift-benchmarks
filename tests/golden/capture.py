"""Record CLI outputs that tests/golden.rs replays byte-for-byte.

usage (from the repository root, with a built binary): python3 tests/golden/capture.py
Only rerun this when an output change is intended.
"""
import json
import subprocess
from pathlib import Path

ACL = "target/debug/acl"
cases = []
contracts = sorted(
    str(p) for root in ["examples", "fixtures", "benchmark/react/contract", "tests/accept", "tests/reject"]
    for p in Path(root).rglob("*.acl")
)
for path in contracts:
    cases.append(["check", path])
for spec in ["examples/author/spec.json", "benchmark/react/contract/spec.json"]:
    cases.append(["init", spec])
cases += [
    ["run", "examples/greeting.acl", "examples/input.json", "examples/proposals.json"],
    ["update", "benchmark/react/contract/v1.acl", "benchmark/react/contract/rules.txt", "benchmark/react/contract/cases.json"],
    ["validate-update", "benchmark/react/contract/v1.acl", "benchmark/react/contract/v2.acl", "benchmark/react/contract/cases.json"],
    ["validate-update", "benchmark/react/contract/v1.acl", "benchmark/react/contract/v1.acl", "benchmark/react/contract/cases.json"],
]
for arm in ["plain", "acl-v1", "acl-v2"]:
    for version in ["v1", "v2"]:
        cases.append(["run", f"benchmark/react/contract/{version}.acl", "benchmark/react/contract/input.json",
                      f"benchmark/react/results/prospective/{arm}/proposals.json"])
records = []
for args in cases:
    proc = subprocess.run([ACL, *args], capture_output=True, text=True)
    records.append({"args": args, "exit": proc.returncode, "stdout": proc.stdout, "stderr": proc.stderr})
Path("tests/golden/cli.json").write_text(json.dumps(records, indent=1) + "\n")
print(f"recorded {len(records)} invocations")
