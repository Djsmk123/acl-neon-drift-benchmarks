# Fresh Neon Drift builds

The two source directories contain separately authored implementations of the same [brief](../PROMPT.md). The assistant authored both in a single session. The plain release copies its candidate directly. The ACL release loads the supplied Neon Drift contract in the Rust CLI and publishes with `--commit`. Both builds consume their published files. The independent Dart audit occurs after each release decision and cannot influence plain publication.

Each implementation has a clean run and three separately staged fault probes: an unauthorized manifest comment, a change from ten to eleven points, and an incomplete Dart declaration in the UI. The runner only builds and launches clean publications. The headless smoke renders the Flutter app and invokes the controls. This is a comparison of two release processes, with a shared author and one clean sample per flow.

Run from `acl/benchmark` with the built Rust CLI, the original fixture, a populated Flutter SDK and an offline-ready pub cache:

```sh
python3 rebuild/run.py "$HOME/Downloads/neon_drift_acl" "$HOME/fvm/default" out/another-run
```

Use a new destination for each run. Set `PUB_CACHE` to a writable populated cache if required. The runner records process arguments, working directory, UTC start, elapsed wall time and exit code in `events.jsonl`, and captures standard output and error separately for each step. The ACL release stdout contains its original receipt. Results include source hashes and build sizes. Generator transcripts and per-arm billing are unavailable.

Open `out/fresh/index.html` to inspect the completed dashboard and logs. To launch its web builds, serve the entire output directory:

```sh
python3 -m http.server 8080 --bind 127.0.0.1 --directory out/fresh
```

Visit `http://127.0.0.1:8080/` and choose a build.
