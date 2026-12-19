# Run, reproduce and publish

The checked-in site contains the fresh-build dashboard, both fresh games, both matched-source games, normalized execution logs and comparison data. Machine-specific home and workspace paths in the public logs are normalized. Open the site root for links.

## Preview

From the repository root, run:

```sh
python3 -m http.server 8080 --bind 127.0.0.1 --directory docs
```

Visit http://127.0.0.1:8080/. Serving these prebuilt files needs only Python. Each game includes its web renderer.

## Reproduce the measurements

Install Rust with Cargo, Python 3 with SQLite JSON support, Node with Ajv 8, and Flutter. The recorded builds used Flutter 3.47.0 and Dart 3.13.0. The runners assume a Unix shell; the fresh engine smoke runner supports macOS and Linux with the matching cached desktop engine. Prime the Flutter SDK web and desktop artifacts and pub dependencies before running the offline build. Use a writable SDK and cache. Use trusted fixture code with the supplied Dart adapter.

```sh
cargo build --locked
export FLUTTER_BIN="$(command -v flutter)"
# Set FLUTTER_ROOT to the actual SDK installation directory.
export ACL_DART="$FLUTTER_ROOT/bin/cache/dart-sdk/bin/dart"
# Set AJV_MODULE to the absolute package directory if Ajv 8 is outside Node's module path.
mkdir -p benchmark/out
bash benchmark/build_pair.sh "$PWD/fixtures/neon_drift" benchmark/out/paired-repeat
python3 benchmark/rebuild/run.py fixtures/neon_drift "$FLUTTER_ROOT" benchmark/out/fresh-repeat
python3 scripts/package_site.py benchmark/out/fresh-repeat benchmark/out/paired-repeat
```

Choose fresh output directories on subsequent runs. The reproducible paired runner writes new decisions to its own results.json. The original comparison CSV and architecture report describe the recorded run. See benchmark/README.md and benchmark/rebuild/README.md for what each measurement covers.

## Publish with GitHub Pages

The script creates a public repository named acl-neon-drift-benchmarks in the authenticated GitHub account, pushes main and configures Pages to serve /docs. Run it from the repository root with GitHub CLI authenticated for repository creation, git push and Pages administration. The first Pages deployment can take several minutes.

```sh
gh auth status
gh auth setup-git
bash scripts/publish.sh
```

For Claude headless, use the same authenticated terminal and repository directory:

```sh
claude -p 'Run bash scripts/publish.sh once. Report its exit status, repository URL and Pages URL. If it fails, report the error.' --allowedTools 'Bash(bash scripts/publish.sh)'
```

After deployment, check the returned Pages URL and launch each game from the dashboard. Future pushes to main update the site. If a repository with the same name already exists, inspect it before adding its URL as origin; the script does not automatically adopt it.
