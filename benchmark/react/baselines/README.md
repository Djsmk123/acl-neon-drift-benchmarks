# Script and policy-engine baselines

Does ACL decide anything a plain script or an existing policy engine can't? Here the Pulse Warden v1 and v2 contracts are re-implemented two ways and run on exactly the same inputs as ACL:

- **[python/policy.py](python/policy.py):** a plain Python script. `v2()` calls `v1()` and then adds two checks. It prints a JSON decision with SHA-256 hashes of the policy, the input and the proposal, and exits non-zero on rejection.
- **[rego/](rego):** OPA/Conftest policies (OPA 1.23.3, Conftest 0.71.1). `rego/v1` is contract v1. Contract v2 is `rego/v1` loaded unchanged plus `rego/v2-extra`.

[compare.py](compare.py) runs all three implementations on every case and writes [results.json](results.json).

## Agreement

| Cases | Decisions | ACL accepts / rejects | All three agree |
|---|---:|---:|---:|
| Committed records: both rounds of real candidates, plus 15 probes, under v1 and v2 | 42 | 15 / 27 | 42 |
| Frozen proof fixtures under v1 and v2 | 10 | 4 / 6 | 10 |
| Seeded random malformed proposals (200 × v1, v2) | 400 | 41 / 359 | 400 |
| **Total** | **452** | | **452** |

The fuzzer generates missing and extra output fields, strings, booleans, decimals and `null` where integers belong, an extra key on the proposal, non-string content, duplicate writes, writes outside the allowed paths, too many writes, and token counts on either side of the ceiling. Agreement is on the verdict. Reason strings differ in format, and Conftest reports every failing rule while ACL stops at the first.

**Conclusion.** For this benchmark, every ACL decision is reproduced by a 59-line Python script and by a 51-line Rego policy. On decisions alone, the script baseline matches ACL. The case for ACL therefore has to rest on something other than which deliveries it accepts.

## Where they differ

| | ACL | Python script | Rego / Conftest |
|---|---|---|---|
| Rule source | 7-line `spec.json` → `acl init` → 18-line contract; v2 adds 2 lines | 59 code lines; v2 adds a 10-line function | 48 lines for v1; v2 adds a 3-line file |
| A type mismatch, a missing field, or a reference to an unknown field | Rejected when the contract is checked (`acl check`) | Found only when that line runs | Found only at run time, and a missing field makes a rule **not fire** (below) |
| Proof that v2 only adds rules | Automatic: `acl validate-update` compares interface, permissions, budgets and existing assertions, runs fixtures and emits hashes. Four tamper controls refused. | By convention only: a reviewer must confirm that `v2()` still calls `v1()` and that `v1()` didn't change | By construction, if `rego/v1` is byte-identical and `v2-extra` contains only `deny contains …` rules. Both are checkable with a hash and a grep. Not automated here. |
| Replay | `acl verify RECORD` re-executes and compares the receipt | Re-run the script with the hashed files | Re-run Conftest with the same files |
| Engine maturity and tooling | This repo | Any CI | CNCF-graduated engine with testing, formatting and a large ecosystem |
| Expressiveness beyond these rules | Equality and Int comparisons only; no strings with spaces, no and/or | Unlimited | Rich (sets, comprehensions, functions) |

**What happens when a field is missing.** Loaded on their own, the two v2 Rego rules *pass* a proposal that lacks `combo_passed` and `output_tokens` (`2 tests, 2 passed`). In Rego a comparison with an undefined value is itself undefined, so the `deny` rule never fires. The full policy is safe only because v1's schema rule catches the missing field. In ACL the same delivery fails with `schema mismatch`, and the type checker rejects a contract that refers to a field it doesn't declare. Python sits in between: a missing key raises an exception and the run errors out, so it fails safe as long as CI treats a crash as a rejection.

## What this means for ACL

- **Decisions.** Not a differentiator on this data: three implementations, the same 452 verdicts.
- **Potential differentiators.** Static checking of contracts, failing safe on missing data, and the automatic proof that an update only adds rules. Rego gets close on additivity with a convention you could enforce in CI. Neither baseline checks contracts before they run.
- **Human effort.** Not measured. The size of the rules says little, and all three versions here were written by a model. Comparing authoring and review effort needs people writing rules for new escaped defects. That is the pilot.
- **Type safety.** The type-safety work strengthens exactly the properties above that might differentiate ACL. It does nothing to change the verdicts, which the baselines already match.

## Run

```sh
cargo build --locked            # from the repo root
brew install opa conftest       # or any OPA 1.x / Conftest install
python3 benchmark/react/baselines/compare.py 200
```
