#!/usr/bin/env python3
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

files = json.load(sys.stdin)
oracle = Path(os.environ["ACL_DART_ORACLE"]).read_bytes()
with tempfile.TemporaryDirectory() as directory:
    work = Path(directory)
    (work / "game.dart").write_text(files["lib/game.dart"], encoding="utf-8")
    (work / "acceptance.dart").write_bytes(oracle)
    try:
        run = subprocess.run(
            [os.environ["ACL_DART"], "--disable-dart-dev", "acceptance.dart"],
            cwd=work, capture_output=True, text=True, timeout=int(os.environ.get("ACL_TIMEOUT_SECONDS", "20")),
        )
        cases = re.findall(r"^(PASS|FAIL) (\d\d) (.*)$", run.stdout, re.MULTILINE)
        passed = run.returncode == 0 and sorted((status, number) for status, number, _ in cases) == [
            ("PASS", f"{number:02}") for number in range(1, 15)
        ]
        result = {"passed": passed, "cases": cases, "exit": run.returncode}
    except subprocess.TimeoutExpired:
        result = {"passed": False, "reason": "timeout"}
result["oracle_sha256"] = hashlib.sha256(oracle).hexdigest()
print(json.dumps(result))
