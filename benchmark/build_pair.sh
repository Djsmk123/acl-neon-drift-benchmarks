#!/usr/bin/env bash
set -eu
bench=$(cd "$(dirname "$0")" && pwd)
fixture=${1:?supply path to neon_drift_acl}
dest=${2:?supply a new output directory}
mkdir "$dest"
dest=$(cd "$dest" && pwd)
fixture=$(cd "$fixture" && pwd)
flutter=${FLUTTER_BIN:-flutter}
export ACL_DART=${ACL_DART:?set to the Dart SDK executable}
export ACL_DART_ORACLE="$fixture/oracle/logic_standalone.dart"
cmp "$bench/PROMPT.md" "$fixture/brief.md"
PYTHONDONTWRITEBYTECODE=1 python3 "$fixture/run_experiment.py" --dart "$ACL_DART" --out "$dest/cases" | tee "$dest/experiment.jsonl"
mkdir "$dest/apps"
cp -R "$dest/cases/clean/candidate" "$dest/apps/plain"
"$bench/../target/debug/acl" gate "$fixture/contract/game.acl" "$dest/cases/scaffold" "$dest/cases/clean/candidate" dart_logic "$bench/../examples/dart_logic.py" --commit "$dest/apps/acl" > "$dest/clean.receipt.json"
diff -r "$dest/apps/plain" "$dest/apps/acl"
python3 "$bench/compare.py" "$dest/cases" "$fixture" > "$dest/results.json"
for arm in plain acl; do
  (
    cd "$dest/apps/$arm"
    mkdir web test
    cp "$fixture/oracle/ui_test.dart" test/
    cp "$bench/index.html" web/
    "$flutter" pub get --offline
    "$flutter" build web --no-pub --no-web-resources-cdn
  )
done
