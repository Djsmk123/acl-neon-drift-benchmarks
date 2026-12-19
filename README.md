# Agent Contract Language 0.1

[Benchmark dashboard](docs/index.html) · [Setup and GitHub Pages publishing guide](SETUP.md) · [Original Flutter fixture](fixtures/neon_drift)

ACL accepts agent proposals through a JSON interface. A Rust interpreter checks each proposed write, evaluates assertions against its own staged files, and publishes an accepted file map in an execution record. The example deliberately attempts a forbidden write before producing a valid greeting.

## Run the example

```sh
cargo build --locked
target/debug/acl check examples/greeting.acl
target/debug/acl build examples/greeting.acl
target/debug/acl run examples/greeting.acl examples/input.json examples/proposals.json > run.json
target/debug/acl verify run.json
target/debug/acl replay run.json
```

Both compiler commands emit the checked plan as JSON. Replace the proposals filename with `-` to pipe proposals from an external agent. The interpreter does not launch or isolate that producer. Give a live model the contract and input through a proposal-only integration.

## Normative syntax

UTF-8 source uses one declaration per line. Blank lines and lines starting with `#` after trimming are ignored. Tokens are separated by whitespace, including around operators. Literal strings containing spaces must encode them with JSON escapes. Declarations may appear in any order.

```text
contract IDENT vMAJOR.MINOR {
  input IDENT TYPE
  output IDENT TYPE
  allow write "PATTERN"
  deny write "PATTERN"
  budget attempts INTEGER
  budget calls INTEGER
  infer IDENT
  require TERM OP TERM
  invariant TERM OP TERM
  ensure TERM OP TERM
}
```

Identifiers start with an ASCII letter and continue with ASCII letters, digits or underscores. Version components are unsigned decimal digits. Both budgets (1 through 10000), exactly one inference stage and at least one postcondition are mandatory. Other declarations are optional and repeatable. Input and output field names must be unique within their respective schemas. Objects must contain exactly their declared fields. Types are JSON strings, booleans and signed 64-bit integers, spelled `String`, `Bool` and `Int`.

Terms are primitive JSON literals, `input.FIELD`, `output.FIELD`, `modified_files` or `file["relative/path"]`. Outputs are visible only in postconditions. File state is visible in invariants and postconditions. Missing files fail comparisons, including inequality. Equality and inequality require matching types. Ordered comparisons (`<=`, `>=`) require integers.

## Execution semantics

1. Compile and type-check all assertions. Validate input and evaluate preconditions once. Invalid source, input or preconditions abort before inference.
2. Consume the ordered JSON array of proposals, one per attempt, up to the attempt limit. Each proposal has exactly two fields, `output` and `writes`. Validate output against the schema. Start with an empty virtual filesystem and evaluate invariants.
3. Process writes in array order. Each consumes one call from the run-wide budget, including denied writes. Each write has exactly two string fields, `path` and `content`. Path components contain only ASCII letters, digits, dots, underscores and hyphens. Empty components and the components `.` and `..` are invalid. Rules match an exact path or descendants of a directory using a trailing `/**`. At least one allow must match and any matching deny overrides it.
4. Replace the staged file contents and check all invariants after each write. The modified-file count is the number of distinct staged paths. Check postconditions after the last write. On any violation discard the whole attempt, record its first failure and try the next proposal. Calls already consumed stay charged.
5. Publish the first verified output and file map. Exhaustion produces a failed record with a null result. Exit codes are 0 for verified execution or successful compilation, 1 for exhausted execution, and 2 for invalid requests or inconsistent evidence.

## Evidence and scope

### Baseline-backed artifact gate

`acl gate CONTRACT BASELINE CANDIDATE VALIDATOR ADAPTER` checks an existing candidate against a baseline. Gate contracts have a separate entry point and start with `gate NAME v1`. Declare exact paths with `allow change PATH`, require their presence with `require file PATH`, and select one named verifier with `verify NAME`. Additions, edits and deletions all require permission. Directory snapshots contain UTF-8 regular files and reject symbolic links. Both directories should be stable during collection.

After file policy passes, ACL sends the captured candidate path-to-text map to the caller-selected executable on standard input. That executable must exit zero and return a JSON object containing a boolean `passed`. A false verdict rejects the candidate; launch and protocol errors abort the run. The receipt includes both snapshot digests and validator evidence. Recheck a gate by repeating the command with the original directories and adapter. The gate leaves both directories untouched.

For the Neon Drift fixture, set `ACL_DART` to the absolute Dart executable and `ACL_DART_ORACLE` to the fixture's `oracle/logic_standalone.dart`. With the directories generated by the fixture's experiment runner:

```sh
target/debug/acl gate examples/neon.acl "$cases/scaffold" "$cases/clean/candidate" dart_logic ./examples/dart_logic.py
```

The included adapter runs trusted Dart fixtures with a 20-second test timeout. The subprocess inherits host permissions; running untrusted candidate code requires external isolation. Adapter selection is a caller trust decision.

The original Neon Drift `contract NAME 0.1` dialect also works directly with `check`, `build`, and `gate`. Its allowed artifacts must exist, protected paths must exist unchanged, and `require logic tests 14` binds the named `dart_logic` adapter. The bundled adapter applies the contract timeout to Dart. Both outcome declarations are required. To publish the accepted text snapshot, supply a new destination:

```sh
contract="$HOME/Downloads/neon_drift_acl/contract/game.acl"
target/debug/acl check "$contract"
target/debug/acl gate "$contract" "$cases/scaffold" "$cases/clean/candidate" dart_logic ./examples/dart_logic.py --commit "$cases/verified-clean"
```

### Proposal execution records

Records contain source, input, all supplied proposals, per-attempt outcomes, call count and the committed result. Source hashing uses exact UTF-8 bytes. Other SHA-256 digests cover compact serde_json serialization with sorted object keys. Replay and verify independently compile and execute the embedded data, comparing every receipt field. Keep records private if proposals contain sensitive content.

Records are unsigned. Anyone able to replace the entire record can generate a consistent replacement. A CI consumer must pin its expected contract and inputs independently. Proposal execution uses in-memory writes and deterministic assertions. Attempt and call budgets govern execution steps. Input size, host memory, model time and provider cost require limits in the calling application.
