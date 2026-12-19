"""Collect the two completed benchmark runs into a GitHub Pages directory."""
from pathlib import Path
import re
import shutil
import sys

repo = Path(__file__).resolve().parents[1]
out = repo / "benchmark/out"
docs = repo / "docs"
fresh = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else out / "fresh"
paired = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else out

def copy(source, destination):
    target = docs / destination
    target.parent.mkdir(parents=True, exist_ok=True)
    if source.is_dir():
        shutil.copytree(source, target, dirs_exist_ok=True, ignore=shutil.ignore_patterns(".DS_Store", ".last_build_id"))
    else:
        shutil.copyfile(source, target)

for name in ["index.html", "logs", "results.json", "events.jsonl", "scaffold"]:
    copy(fresh / name, Path("fresh") / name)
for arm in ["plain", "acl"]:
    copy(fresh / arm / "app/build/web", Path("fresh") / arm / "app/build/web")
    copy(paired / "apps" / arm / "build/web", Path("paired") / arm)
for name in ["comparison.csv", "PROMPT.md", "README.md", "ARCHITECTURE.md", "results.json"]:
    copy(repo / "benchmark" / name, Path("paired") / name)
if (paired / "results.json").is_file():
    copy(paired / "results.json", "paired/results.json")
for path in sorted(paired.glob("*.log")) + sorted(paired.glob("*.receipt.json")) + sorted(paired.glob("*.jsonl")):
    copy(path, Path("paired/logs") / path.name)
copy(paired / "cases/summary.json", "paired/logs/summary.json")
for case in (paired / "cases").glob("*/receipt.json"):
    copy(case, Path("paired/logs") / case.parent.name / case.name)
    copy(case.parent / "posthoc_baseline_tests.json", Path("paired/logs") / case.parent.name / "posthoc_baseline_tests.json")
for path in [*list((docs / "fresh/logs").glob("*.txt")), docs / "fresh/events.jsonl", *list((docs / "paired/logs").glob("*.log"))]:
    content = path.read_text().replace(str(repo), "/workspace/acl").replace(str(Path.home()), "/home/benchmark")
    content = re.sub(r"/(?:private/)?var/folders/[^/]+/[^/]+/T/", "/tmp/", content)
    path.write_text(content)
copy(repo / "SETUP.md", "SETUP.md")
