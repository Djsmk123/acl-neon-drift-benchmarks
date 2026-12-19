"""Run the paired release experiment with a local Flutter SDK and Neon Drift fixture."""
import argparse
import datetime
import hashlib
import html
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import time

root = Path(__file__).resolve().parent
bench = root.parent
parser = argparse.ArgumentParser()
parser.add_argument("fixture", type=Path)
parser.add_argument("sdk", type=Path)
parser.add_argument("output", type=Path)
args = parser.parse_args()
fixture, sdk, output = (path.resolve() for path in (args.fixture, args.sdk, args.output))
output.mkdir(parents=True, exist_ok=False)
logs = output / "logs"
logs.mkdir()
dart = sdk / "bin/cache/dart-sdk/bin/dart"
flutter = sdk / "bin/flutter"
contract = fixture / "contract/game.acl"
environment = dict(os.environ, ACL_DART=str(dart), ACL_DART_ORACLE=str(fixture / "oracle/logic_standalone.dart"),
                   CI="true", FLUTTER_SUPPRESS_ANALYTICS="true", XDG_CONFIG_HOME=str(output / "config"))
events = []
results = []

def run(label, command, cwd, expected=(0,), stdin=None):
    started = datetime.datetime.now(datetime.timezone.utc).isoformat()
    begin = time.monotonic()
    proc = subprocess.run(command, cwd=cwd, env=environment, input=stdin, text=True, capture_output=True)
    elapsed = round(time.monotonic() - begin, 3)
    for stream in ("stdout", "stderr"):
        (logs / f"{label}.{stream}.txt").write_text(getattr(proc, stream))
    event = dict(step=label, utc=started, seconds=elapsed, exit=proc.returncode,
                 command=list(map(str, command)), cwd=str(cwd))
    events.append(event)
    with (output / "events.jsonl").open("a") as file:
        print(json.dumps(event), file=file)
    if proc.returncode not in expected:
        raise RuntimeError(f"{label} exited {proc.returncode}; see {logs}")
    return proc, elapsed

def snapshot(path):
    return {item.relative_to(path).as_posix():hashlib.sha256(item.read_bytes()).hexdigest()
            for item in sorted(path.rglob("*")) if item.is_file()}

scaffold = output / "scaffold"
scaffold.mkdir()
for name in ("BRIEF.md", "pubspec.yaml"):
    shutil.copy2(fixture / "baseline" / name, scaffold / name)
assert (bench / "PROMPT.md").read_bytes() == (scaffold / "BRIEF.md").read_bytes()
run("toolchain", [flutter, "--version"], output)
adapter = bench.parent / "examples/dart_logic.py"
for arm in ("plain", "acl"):
    source = output / arm / "candidate"
    shutil.copytree(scaffold, source)
    shutil.copytree(root / arm / "lib", source / "lib")
    probes = []
    for case in ("clean", "manifest", "scoring", "ui_syntax"):
        candidate = source
        if case != "clean":
            candidate = output / arm / case
            shutil.copytree(source, candidate)
        if case == "manifest":
            with (candidate / "pubspec.yaml").open("a") as file:
                print("# modified by probe", file=file)
        if case == "scoring":
            path = candidate / "lib/game.dart"
            code = path.read_text()
            assert code.count("score += 10;") == 1
            path.write_text(code.replace("score += 10;", "score += 11;"))
        if case == "ui_syntax":
            with (candidate / "lib/main.dart").open("a") as file:
                print("void invalid(", file=file)
        tag = f"{arm}-{case}"
        dest = output / arm / "published" / case
        dest.parent.mkdir(exist_ok=True)
        if arm == "acl":
            proc, seconds = run(tag+"-release", [bench.parent / "target/debug/acl", "gate", contract,
                scaffold, candidate, "dart_logic", adapter, "--commit", dest], output, (0,1))
            decision = json.loads(proc.stdout)
        else:
            _, seconds = run(tag+"-release", ["cp","-R",candidate,dest],output)
            decision = {"status":"PUBLISHED","violations":[]}
        assert dest.exists() == (decision["status"] in ("PUBLISHED","VERIFIED"))
        if dest.exists():
            assert snapshot(dest) == snapshot(candidate)
        facts = {key:(candidate / key).read_text() for key in snapshot(candidate)}
        audit, _ = run(tag+"-audit", [adapter], output, stdin=json.dumps(facts))
        evidence = json.loads(audit.stdout)
        probes.append(dict(case=case, status=decision["status"], violations=decision["violations"],
                           published=dest.exists(), seconds=seconds, files=snapshot(candidate),
                           passed=sum(row[0]=="PASS" for row in evidence["cases"])))
    app = output / arm / "app"
    shutil.copytree(output / arm / "published/clean", app)
    (app / "web").mkdir()
    shutil.copy2(bench / "index.html", app / "web/index.html")
    run(arm+"-pub", [flutter,"pub","get","--offline"], app)
    _, build_seconds = run(arm+"-build",[flutter,"build","web","--no-pub","--no-web-resources-cdn"],app)
    artifacts = sdk / "bin/cache/artifacts/engine"
    host = {"Darwin":"darwin","Linux":"linux"}[platform.system()]
    engine = next(directory for directory in sorted(artifacts.glob(host+"-*")) if (directory / "flutter_tester").is_file())
    dill = app / "build/smoke.dill"
    run(arm+"-smoke-compile",[dart.parent / "dartaotruntime",engine / "frontend_server_aot.dart.snapshot",
        "--sdk-root",str(artifacts / "common/flutter_patched_sdk")+"/","--target=flutter","--packages",
        app / ".dart_tool/package_config.json","--output-dill",dill,bench / "smoke.dart"],app)
    smoke, _ = run(arm+"-smoke",[engine/"flutter_tester","--disable-vm-service","--enable-software-rendering",
                       "--flutter-assets-dir="+str(app/"build/web/assets"),dill],app)
    assert "SMOKE PASS" in smoke.stdout
    results.append(dict(arm=arm,build_seconds=build_seconds,smoke=True,probes=probes,
                        js_bytes=(app/"build/web/main.dart.js").stat().st_size))

data = dict(arms=results,inputs=snapshot(scaffold),tokens=None,model_cost_usd=None,
            contract_sha256=hashlib.sha256(contract.read_bytes()).hexdigest(),
            oracle_sha256=hashlib.sha256((fixture/"oracle/logic_standalone.dart").read_bytes()).hexdigest())
(output / "results.json").write_text(json.dumps(data,indent=2))
def links(event):
    label = html.escape(event["step"])
    return f'<tr><td>{label}</td><td>{event["seconds"]:.3f}s</td><td>{event["exit"]}</td><td><a href="logs/{label}.stdout.txt">stdout</a> · <a href="logs/{label}.stderr.txt">stderr</a></td></tr>'
body = (root/"dashboard.html").read_text()
for result in results:
    arm=result["arm"]
    body = body.replace("{{"+arm+"-build}}",f'{result["build_seconds"]:.2f} s')
    body = body.replace("{{"+arm+"-gate}}",f'{result["probes"][0]["seconds"]:.3f} s')
rows = []
for plain, gated in zip(results[0]["probes"],results[1]["probes"]):
    cells = []
    for probe in (plain,gated):
        label = "Published" if probe["published"] else "Rejected"
        cells.append(f'<td>{label} · {probe["passed"]}/14</td>')
    rows.append("<tr><th>"+html.escape(plain["case"])+"</th>"+"".join(cells)+"</tr>")
body = body.replace("{{rows}}","".join(rows)).replace("{{events}}","".join(map(links,events)))
(output/"index.html").write_text(body)
print(output/"index.html")
