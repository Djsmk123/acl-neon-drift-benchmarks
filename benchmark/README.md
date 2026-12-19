# Neon Drift paired build

The existing Neon Drift implementation is the common candidate. Both clean arms used the same Dart files, package manifest, Flutter 3.47.0 SDK, Dart 3.13.0 SDK, local web bootstrap and bundled CanvasKit. The plain arm copied the candidate directly. The Rust arm published the snapshot accepted by the original `contract/game.acl`. The shared HTML and UI test were added to both build directories after publication. The Rust receipt covers game source and manifest, not the release bundle.

## Results

| Candidate | Passing logic cases | Plain publication | Dart tests alone¹ | Rust ACL | JSON Schema + Ajv | SQL + SQLite |
|---|---:|---|---|---|---|---|
| Clean | 14/14 | Yes | Pass | Accept | Accept | Accept |
| Lane overflow | 13/14 | Yes | Fail | Reject | Reject | Reject |
| Pause regression | 13/14 | Yes | Fail | Reject | Reject | Reject |
| Collision regression | 12/14 | Yes | Fail | Reject | Reject | Reject |
| Seed regression | 13/14 | Yes | Fail | Reject | Reject | Reject |
| Manifest edit | 14/14 | Yes | Pass | Reject | Reject | Reject |

¹ The tests-only column is the observed Dart oracle exit status. Plain publication never consults it. ACL checks paths before executing Dart, so its manifest rejection has no Dart evidence; the 14/14 observation for that row comes from the independently tested copy. JSON Schema and SQL consume a trusted collector’s file inventory, changed paths, and post-hoc Dart exit and counts. They do not run Dart or publish an app. The full observations and Rust receipts are in [results.json](results.json).

The two release builds produced identical `main.dart.js` with SHA-256 `2353688c8f644664d5ecf2798fb565a26013415a571c4ec52b50e8c0399f23ff`. Flutter generated different bootstrap and build identifiers. Clean web compilation took 14.8 seconds plain and 14.3 seconds gated, once each, sequentially. These timings exclude gate execution and do not establish a speed difference. One clean source, five deliberately broken copies and zero fresh model generations give no estimate of model quality, cost savings or natural defect rates.

Both clean apps also launched in the Flutter headless engine. [smoke.dart](smoke.dart) rendered each app and invoked the Left, Right, Pause, Resume and Restart controls. The standard widget-test launcher hit the environment’s loopback socket restriction before executing its test. The direct-engine smoke exercised the control callbacks; browser pointer input, keyboard events, mobile device rendering and Flutter 3.24 compatibility remain unmeasured.

## Repeat or play

**Additional UI-only counterexample.** In a seventh, separate copy, appending an incomplete Dart function declaration to `lib/main.dart` produced a Rust gate receipt of `VERIFIED` and a Flutter compilation error. The allowed UI path changed and all 14 game-logic cases still passed. Adding a build requirement over the same candidate digest would catch this class of failure. This probe is outside the six-case matrix.

See [the architecture comparison](ARCHITECTURE.md) for the shared-prompt requirements for every named competitor and a protocol for measuring fresh generations.

Use the exact contents of [PROMPT.md](PROMPT.md) for every generator. Keep framework configuration outside the prompt. The original scaffold, game candidate and independent validators come from the supplied `neon_drift_acl` directory.

```sh
# From acl/. Requires a built Rust CLI, Python with SQLite JSON support,
# Node with Ajv 8, and an offline-ready Flutter SDK and pub cache.
export FLUTTER_BIN="$HOME/fvm/default/bin/flutter"
export ACL_DART="$HOME/fvm/default/bin/cache/dart-sdk/bin/dart"
# If Ajv is installed outside Node's normal search path:
export AJV_MODULE=/opt/homebrew/lib/node_modules/vercel/node_modules/ajv
bash benchmark/build_pair.sh "$HOME/Downloads/neon_drift_acl" benchmark/repeat
python3 -m http.server 8080 --bind 127.0.0.1 --directory benchmark/out/apps/acl/build/web
```

Open localhost on port 8080 to play the existing build. Use `plain` in the directory path to serve the other build. The repeat script requires a fresh destination, captures its own results and leaves the original experiment unchanged.
