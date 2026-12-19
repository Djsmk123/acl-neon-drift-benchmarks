"""Re-evaluate the six trusted fixture candidates. Run after run_experiment.py."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import sqlite3
import subprocess

ROOT = Path(__file__).resolve().parent
parser = argparse.ArgumentParser()
parser.add_argument("cases", type=Path)
parser.add_argument("fixture", type=Path)
args = parser.parse_args()
rows = []

def snapshot(folder):
    return {p.relative_to(folder).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest()
            for p in folder.rglob("*") if p.is_file()}

baseline = snapshot(args.cases / "scaffold")
database = sqlite3.connect(":memory:")
for candidate in sorted(args.cases.glob("*/candidate")):
    files = snapshot(candidate)
    scope = sorted(key for key in baseline.keys() | files.keys() if baseline.get(key) != files.get(key))
    report = json.loads((candidate.parent / "posthoc_baseline_tests.json").read_text())
    facts = dict(changed=scope, files=sorted(files), passed=report["pass"], failed=report["fail"], exit=report["exit"])
    node = subprocess.run(["node", "-e", """
        const fs = require('fs');
        const Ajv = require(process.env.AJV_MODULE || 'ajv');
        const validate = new Ajv().compile(JSON.parse(fs.readFileSync(process.argv[1])));
        console.log(validate(JSON.parse(fs.readFileSync(0))));
    """, str(ROOT / "evidence.schema.json")], input=json.dumps(facts), capture_output=True, text=True, check=True)
    sql_facts = {**facts, "changed":json.dumps(scope), "files":json.dumps(sorted(files))}
    sql_pass = bool(database.execute((ROOT / "gate.sql").read_text(), sql_facts).fetchone()[0])
    acl = subprocess.run([ROOT.parent / "target/debug/acl", "gate", args.fixture / "contract/game.acl",
                          args.cases / "scaffold", candidate, "dart_logic", ROOT.parent / "examples/dart_logic.py"],
                         capture_output=True, text=True, env={**os.environ, "ACL_DART_ORACLE":str((args.fixture / "oracle/logic_standalone.dart").resolve())})
    if acl.returncode not in (0, 1):
        raise RuntimeError(acl.stderr)
    receipt = json.loads(acl.stdout)
    published = candidate.parent / "prompt_only_output"
    rows.append(dict(case=candidate.parent.name, facts=facts, plain=snapshot(published)==files,
                     rust_acl=receipt["status"], json_schema=node.stdout.strip()=="true", sql=sql_pass, receipt=receipt))
if len(rows) != 6:
    raise ValueError("expected six fixture cases")
print(json.dumps(rows, indent=2))
