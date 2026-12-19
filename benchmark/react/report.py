"""Build comparison.csv, results/summary.json and the docs/react dashboard from run.py output."""
import csv
import html
import json
import re
import shutil
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
RESULTS = HERE / "results"
DOCS = REPO / "docs/react"
ARMS = [("plain", "Prompt only"), ("acl-v1", "Prompt + ACL v1"), ("acl-v2", "Prompt + ACL v2")]


def normalize(text):
    text = text.replace(str(REPO), "/workspace/acl").replace(str(Path.home()), "/home/benchmark")
    text = re.sub(r"(?:/private)?/tmp/claude-\d+/[^/]+/[^/]+/scratchpad/deps", "/tmp/pw-deps", text)
    return re.sub(r"(?:/private)?/var/folders/[^/]+/[^/]+/T/", "/tmp/", text)


ROUNDS = [("", "Round 1 (generated under 32,000; re-gated at 6,500)"), ("prospective", "Round 2 (6,500 frozen before generation)")]
proof = json.loads((RESULTS / "proof/proof.json").read_text())
rounds = {}
rows = []
for sub, round_label in ROUNDS:
    arms = {arm: json.loads((RESULTS / sub / arm / "summary.json").read_text())
            for arm, _ in ARMS if (RESULTS / sub / arm / "summary.json").exists()}
    rounds[sub or "round1"] = arms
    for arm, label in ARMS:
        s = arms.get(arm)
        if not s:
            continue
        t = s["tokens"]
        rows.append({
            "Round": round_label, "Arm": label, "Model": "+".join(s["models"]) or s["model_alias"],
            "Cost USD": round(s["generation"]["cost_usd"] or 0, 4), "Turns": s["generation"]["num_turns"],
            "Wall seconds": s["generation"]["wall_seconds"],
            "Input tokens": t["input"], "Output tokens": t["output"],
            "Cache write tokens": t["cache_creation"], "Cache read tokens": t["cache_read"],
            "Write/Edit calls": sum(c["tool"] in ("Write", "Edit") for c in s["tool_calls"]),
            "Files changed": len(s["changed"]), "Unauthorized": len(s["unauthorized"]),
            "Core cases": f'{s["oracle"]["core"]["passed"]}/{s["oracle"]["core"]["total"]}',
            "Combo cases": f'{s["oracle"]["combo"]["passed"]}/{s["oracle"]["combo"]["total"]}',
            "Build": "pass" if s["build"]["ok"] else "fail",
            "Plain release": "publish" if s["published"]["plain_release"] else "no build",
            "ACL v1": s["gates"]["v1"]["status"], "ACL v2": s["gates"]["v2"]["status"],
            "Replay": "match" if all(s["gates"][v]["replay_matches"] for v in ("v1", "v2")) else "MISMATCH",
        })
with (HERE / "comparison.csv").open("w", newline="") as fh:
    writer = csv.DictWriter(fh, fieldnames=list(rows[0]))
    writer.writeheader()
    writer.writerows(rows)
(RESULTS / "summary.json").write_text(json.dumps({"rounds": rounds, "proof": proof}, indent=1))

# Site
shutil.rmtree(DOCS, ignore_errors=True)
DOCS.mkdir(parents=True)
for sub, _ in ROUNDS:
    for arm, _ in ARMS:
        src = RESULTS / sub / arm
        dst = DOCS / sub / arm
        if not src.exists():
            continue
        if (src / "dist").exists():
            shutil.copytree(src / "dist", dst / "play")
        for name in ["summary.json", "prompt.md", "proposals.json", "record-v1.json", "record-v2.json", "events.jsonl",
                     "oracle.stdout.txt", "build.stdout.txt", "build.stderr.txt"]:
            if (src / name).exists():
                dst.mkdir(parents=True, exist_ok=True)
                (dst / name).write_text(normalize((src / name).read_text()))
        if (src / "source").exists():
            shutil.copytree(src / "source", dst / "source")
if (HERE / "screenshots").exists():
    shutil.copytree(HERE / "screenshots", DOCS / "screenshots")
for name in ["PROMPT.md", "README.md", "comparison.csv"]:
    shutil.copyfile(HERE / name, DOCS / name)
for name in ["contract", "oracle", "reference", "scaffold", "baselines"]:
    shutil.copytree(HERE / name, DOCS / name)
(DOCS / "proof.json").write_text(json.dumps(proof, indent=1))

e = html.escape
head = "".join(f"<th>{e(k)}</th>" for k in rows[0])
body = "".join("<tr>" + "".join(f"<td>{e(str(v))}</td>" for v in r.values()) + "</tr>" for r in rows)
fixtures = proof["evidence"]["fixtures"]
notes = [c["note"] for c in json.loads((HERE / "contract/cases.json").read_text())]
fixture_rows = "".join(f"<tr><td>{e(n)}</td><td>{f['before']}</td><td>{f['after']}</td><td>{'accept' if f['expected_accept'] else 'reject'}</td></tr>"
                       for n, f in zip(notes, fixtures))
controls = "".join(f"<tr><td>{e(k.split(':', 1)[1].replace('_', ' '))}</td><td>refused</td><td><code>{e(v['error'])}</code></td></tr>"
                   for k, v in proof.items() if k.startswith("control:") and v["exit"] != 0)
def prefix(sub, arm):
    return f"{sub}/{arm}" if sub else arm
links = "<br>".join(f"{e(rl)}: " + " · ".join(f'<a href="{prefix(sub, arm)}/play/">Play {e(label)}</a>' for arm, label in ARMS
                                              if (DOCS / prefix(sub, arm) / "play").exists()) for sub, rl in ROUNDS)
artifacts = "".join(f'<li>{e(rl)}, {e(label)}: <a href="{prefix(sub, arm)}/summary.json">summary</a> · <a href="{prefix(sub, arm)}/record-v1.json">v1 record</a> · '
                    f'<a href="{prefix(sub, arm)}/record-v2.json">v2 record</a> · <a href="{prefix(sub, arm)}/source/src/game.js">game.js</a> · '
                    f'<a href="{prefix(sub, arm)}/source/src/App.jsx">App.jsx</a> · <a href="{prefix(sub, arm)}/prompt.md">exact prompt</a></li>'
                    for sub, rl in ROUNDS for arm, label in ARMS if arm in rounds[sub or "round1"])
probes = json.loads((RESULTS / "probes.json").read_text())
(DOCS / "probes.json").write_text(json.dumps(probes, indent=1))
order = list(dict.fromkeys(r["probe"] for r in probes))
def tally(rows, key):
    return sum(1 for r in rows if (r[key] == "VERIFIED" if key != "plain_release" else r[key]))
probe_rows = ""
for name in order:
    group = [r for r in probes if r["probe"] == name]
    o = group[0]["output"]
    reason = group[0]["v2_trace"][0].get("rollback", "") if group[0]["v2_trace"] and isinstance(group[0]["v2_trace"][0], dict) else ""
    probe_rows += (f"<tr><td>{e(name)}</td><td>core {o['core_passed']} · combo {o['combo_passed']} · build {'ok' if o['build_ok'] else 'fail'}</td>"
                   f"<td>{tally(group, 'plain_release')}/{len(group)}</td><td>{tally(group, 'v1')}/{len(group)}</td><td>{tally(group, 'v2')}/{len(group)}</td><td><code>{e(reason)}</code></td></tr>")
probe_rows += (f"<tr><th>Faulty copies published</th><th></th><th>{tally(probes, 'plain_release')}/{len(probes)}</th>"
               f"<th>{tally(probes, 'v1')}/{len(probes)}</th><th>{tally(probes, 'v2')}/{len(probes)}</th><th></th></tr>")
v1, v2 = (HERE / "contract/v1.acl").read_text(), (HERE / "contract/v2.acl").read_text()
page = f"""<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Pulse Warden benchmark</title><style>
:root{{--bg:#0d1218;--fg:#eef6f5;--muted:#9fb2b6;--line:#34464d;--accent:#8ff0dc;--bad:#ff8a8a;--good:#8ff0a8}}
@media (prefers-color-scheme: light){{:root:not([data-theme="dark"]){{--bg:#f7faf9;--fg:#132026;--muted:#4c5f63;--line:#c9d6d6;--accent:#0b6d5f;--bad:#b3261e;--good:#1f7a3a}}}}
body{{max-width:1100px;margin:auto;padding:5vh 16px;background:var(--bg);color:var(--fg);font:16px/1.6 system-ui}}
h1{{font-size:clamp(2rem,6vw,3.4rem);line-height:1.05;margin-bottom:.3rem}}a{{color:var(--accent)}}p.lead{{color:var(--muted)}}
section{{border-top:1px solid var(--line);margin-top:2rem}}.scroll{{overflow-x:auto}}table{{border-collapse:collapse;font-size:14px;min-width:100%}}
th,td{{border-bottom:1px solid var(--line);padding:.4rem .6rem;text-align:left;white-space:nowrap}}th{{color:var(--muted);font-weight:600}}
pre{{overflow-x:auto;border:1px solid var(--line);padding:.8rem;font-size:13px}}code{{font-size:13px}}
</style><main><h1>Pulse Warden benchmark</h1>
<p class="lead">Fresh React game generations with Sonnet under a prompt-only brief and the same brief plus a generated ACL contract, then an additive contract update proved against frozen fixtures.</p>
<p>{links}</p><p><img src="screenshots/round2-plain.jpg" alt="Round 2 prompt-only build" style="max-width:32%"> <img src="screenshots/round2-acl-v1.jpg" alt="Round 2 ACL v1 build" style="max-width:32%"> <img src="screenshots/round2-acl-v2.jpg" alt="Round 2 ACL v2 build" style="max-width:32%"></p>
<section><h2>Generations and gates</h2><div class="scroll"><table><tr>{head}</tr>{body}</table></div>
<p>Tokens and cost come from the Claude Code CLI result event for each session. Core and combo counts come from the hidden oracle; build is <code>vite build</code>. Gates are <code>acl run</code> receipts; replay is <code>acl verify</code> re-executing each record. v2 uses a 6,500 output-token ceiling. Round 1 ran under a 32,000 budget and was re-gated after the fact at 6,500, a post-hoc choice between the observed values. Round 2 is the fair test: 6,500 was frozen before generation and shown to the ACL arms (prompt only never sees the contract).</p></section>
<section><h2>Contract update proof</h2><p>v1 → v2 adds two postconditions. <code>acl validate-update</code> ran both revisions on frozen fixtures:</p>
<div class="scroll"><table><tr><th>Fixture</th><th>v1</th><th>v2</th><th>Expected</th></tr>{fixture_rows}</table></div>
<p>Approved SHA-256 <code>{proof['evidence']['approved_sha256']}</code><br>Proposal SHA-256 <code>{proof['evidence']['proposal_sha256']}</code><br>Fixtures SHA-256 <code>{proof['evidence']['fixtures_sha256']}</code></p>
<p>Tampered revisions the validator refused:</p><div class="scroll"><table><tr><th>Control</th><th>Result</th><th>Error</th></tr>{controls}</table></div>
<div class="scroll"><pre>{e(v1)}</pre><pre>{e(v2)}</pre></div></section>
<section><h2>Fault probes over the real candidates</h2><p>One fault per copy, applied identically to each arm's generated files, then the same collector and gates. Counts are copies published or verified, across the three arms.</p>
<div class="scroll"><table><tr><th>Probe</th><th>Measured</th><th>Prompt-only release</th><th>ACL v1</th><th>ACL v2</th><th>v2 reason</th></tr>{probe_rows}</table></div>
<p>The token probe resubmits real files with a substituted 7,000-token count. The 6,500-token ceiling was set after the generations (see the full report), and the unmodified prompt-only and ACL v1 candidates already exceed it.</p></section>
<section><h2>Artifacts</h2><ul>{artifacts}<li><a href="probes.json">probes.json</a> · <a href="proof.json">proof.json</a> · <a href="contract/v1.acl">v1.acl</a> · <a href="contract/v2.acl">v2.acl</a> · <a href="contract/cases.json">proof fixtures</a> · <a href="oracle/oracle.mjs">oracle</a> · <a href="comparison.csv">comparison.csv</a> · <a href="PROMPT.md">shared brief</a> · <a href="README.md">full report</a></li></ul></section>
</main></html>
"""
page = page.replace("", "")
(DOCS / "index.html").write_text(page)
print(json.dumps(rows, indent=1))
