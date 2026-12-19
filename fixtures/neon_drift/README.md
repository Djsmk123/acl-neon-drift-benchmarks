# NEON DRIFT: ACL vs. prompt-only prototype

## Scope and limitations
This is a paired **acceptance-gate experiment**, not a blinded benchmark of independent AI-generated games. The nested Codex CLI could not initialize because its home/config was read-only. Both arms receive identical source bytes for each case, created in one ChatGPT coding session. Five explicit fault injections test the acceptance gate. The prompt-only arm intentionally publishes before the oracle runs; this does not describe all real coding harnesses. A real harness can run tests, use hooks, and enforce CI without a DSL.

The downloadable Flutter 3.24.5 SDK provided a standalone Dart VM. Flutter startup was blocked by the environment security review, so the 3D Flutter UI source is included but was **not built, rendered, or widget-tested** here. All 14 pure Dart behavior tests ran via the SDK VM; screenshots, graphics performance, cost, tokens, and independent agent completion times are not measured. The widget smoke test is prepared but not executed.

## Contents
- baseline/: game project without contract (lib/game.dart, lib/main.dart).
- contract/: byte-identical clean game source and game.acl.
- brief.md: identical requirements for each arm.
- oracle/: fixed test suite (14 logic checks and an unexecuted widget test).
- acl_runtime.py: small executable parser/policy checker and post-generation verification gate.
- run_experiment.py: reproducible paired gate test using same candidate per arm.
- results/paired/summary.json: measured results.
- results/paired/*/receipt.json: deterministic verification receipts for ACL.
- results/paired/*/posthoc_baseline_tests.json: external test results for prompt-only publication.
- results/oracle.sha256: hashes of the tests and brief.
- logs/baseline.stderr: failed nested CLI invocation.

## Run the Flutter game locally
Requires Flutter 3.24.5 or compatible later Flutter and a suitable platform. From either clean game folder:
```bash
flutter create --platforms=web .
flutter pub get
flutter run -d chrome
```
Use arrow keys or A/D, touch controls, or swipe. SPACE toggles pause and R restarts. The painter projects 3D world geometry onto 2D canvas using camera depth, then draws objects in depth order. It is not a general-purpose 3D engine.

For native Flutter logic tests and the UI smoke test:
```bash
# from baseline/ or contract/
mkdir -p test
cp ../oracle/acceptance.dart test/logic_test.dart
cp ../oracle/ui_test.dart test/ui_test.dart
flutter test
```

## Reproduce the paired acceptance experiment
Needs Python 3.10+ and the Dart SDK binary (from Flutter), no Python packages.
```bash
# From this package's root. Supply your real SDK path.
python3 run_experiment.py --dart /path/to/flutter/bin/cache/dart-sdk/bin/dart --out results/new-run
```
The output directory must be new. The runner creates candidates for clean code and five deliberately injected regressions; both arms use exactly identical candidate bytes. The prompt-only arm publishes each candidate immediately, then the independent oracle records what would have failed. ACL runs the same oracle and checks file hashes first; only accepted candidates are published to acl_output. Each receipt is rerun and compared for equality. The protected package manifest remains unchanged in accepted output.

The production opportunity is portability and enforcement, not that a DSL inherently outperforms normal CI. This prototype does not intercept tools, prevent malicious code from tampering with process state, provide OS-level isolation for untrusted Dart code, sign receipts, prove arbitrary correctness, or enforce rendering correctness. It performs a deterministic post-build gate over trusted sample candidates, with a timeout, an allowlist, immutable file checks, and real logic tests. It should never run untrusted generated programs without stronger isolation and trusted external verification.

## Results
Clean accepted by both: 14/14. Lane overflow 13/14, pause regression 13/14, incorrect collision 12/14, seed regression 13/14, protected manifest change 14/14. All five mutated cases published by the intentionally ungated arm; all five rejected by ACL. All six ACL receipts were reproduced identically on repeat. This proves the gate catches these specific tested violations, not a statistical improvement in AI code quality.
