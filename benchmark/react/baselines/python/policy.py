"""Plain-script baseline for the Pulse Warden contract.

usage: python3 policy.py v1|v2 INPUT.json PROPOSALS.json
Prints a JSON decision and exits 0 (accepted) or 1 (rejected). v2 runs every v1 check first.
"""
import hashlib
import json
import sys
from pathlib import Path

ALLOWED = {"src/App.css", "src/App.jsx", "src/game.js"}
CALLS = 3
INPUT = {"core_total": int, "combo_total": int, "token_budget": int}
OUTPUT = {"core_passed": int, "combo_passed": int, "build_ok": bool, "output_tokens": int}


def typed(value, kind):
    # bool is a subclass of int in Python; keep them apart like ACL does.
    return type(value) is kind


def schema_ok(value, schema):
    return isinstance(value, dict) and value.keys() == schema.keys() and all(typed(value[k], t) for k, t in schema.items())


def v1(inp, proposal):
    out = proposal.get("output") if isinstance(proposal, dict) else None
    if not isinstance(proposal, dict) or len(proposal) != 2 or not isinstance(proposal.get("writes"), list):
        return "invalid proposal"
    if not schema_ok(out, OUTPUT):
        return "schema mismatch"
    files = {}
    for calls, write in enumerate(proposal["writes"], start=1):
        if calls > CALLS:
            return "call budget exhausted"
        if not isinstance(write, dict) or len(write) != 2 or not isinstance(write.get("content"), str):
            return "invalid write"
        if write.get("path") not in ALLOWED:
            return f"unauthorized write {write.get('path')}"
        files[write["path"]] = write["content"]
    if out["core_passed"] != inp["core_total"]:
        return "ensure failed: core_passed == core_total"
    if out["build_ok"] is not True:
        return "ensure failed: build_ok == true"
    if len(files) != 3:
        return "ensure failed: modified_files == 3"
    return None


def v2(inp, proposal):
    reason = v1(inp, proposal)
    if reason:
        return reason
    out = proposal["output"]
    if out["combo_passed"] != inp["combo_total"]:
        return "ensure failed: combo_passed == combo_total"
    if out["output_tokens"] > inp["token_budget"]:
        return "ensure failed: output_tokens <= token_budget"
    return None


def main():
    version, input_path, proposals_path = sys.argv[1:4]
    inp = json.loads(Path(input_path).read_text())
    proposals = json.loads(Path(proposals_path).read_text())
    if not schema_ok(inp, INPUT):
        sys.exit("input schema mismatch")
    # budget attempts 1: only the first proposal is considered.
    reason = {"v1": v1, "v2": v2}[version](inp, proposals[0]) if proposals else "no proposal"
    digest = lambda data: hashlib.sha256(data).hexdigest()
    print(json.dumps({"policy": version, "status": "FAILED" if reason else "VERIFIED", "reason": reason,
                      "policy_sha256": digest(Path(__file__).read_bytes()),
                      "input_sha256": digest(Path(input_path).read_bytes()),
                      "proposals_sha256": digest(Path(proposals_path).read_bytes())}))
    sys.exit(1 if reason else 0)


if __name__ == "__main__":
    main()
