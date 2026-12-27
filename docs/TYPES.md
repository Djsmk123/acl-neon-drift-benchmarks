# ACL proposal contracts: types and evaluation

This describes the type system of proposal contracts (`contract Name vMAJOR.MINOR { … }`): acl 0.1, the default, and acl 0.2, which a contract opts into. The gate dialect (`gate Name v1`, `contract Name 0.1`) has no expressions and is not covered here. Source: [src/ast.rs](../src/ast.rs), [src/check.rs](../src/check.rs) and [src/eval.rs](../src/eval.rs).

## Pipeline

`parse` reads declarations line by line and reports syntax errors in source order. It then checks completeness: the contract must be closed and have an `infer` stage, both budgets, and at least one `ensure`. `typecheck` resolves every operand against the schemas and produces a `CheckedContract`. The interpreter accepts only a `CheckedContract`. Identifiers (`Ident`) and paths (`RelPath`) can only be constructed by validation.

## Types and terms

Types are `String`, `Int` (a JSON integer that fits in i64) and `Bool`.

| Term | Type | `require` | `invariant` | `ensure` |
|---|---|---|---|---|
| `input.NAME` (declared input) | declared type | yes | yes | yes |
| `output.NAME` (declared output) | declared type | no | no | yes |
| `file["path"]` (valid relative path) | String | no | yes | yes |
| `modified_files` | Int | no | yes | yes |
| JSON literal: string, integer or `true`/`false` | String / Int / Bool | yes | yes | yes |

Operands are single whitespace-free tokens, so string literals cannot contain spaces. Floats, `null`, arrays, objects and integers outside i64 are not literals.

**Checks.** `PHASE LEFT OP RIGHT` type-checks when both operands resolve in that phase and have the same type. `==` and `!=` accept any type; `<=` and `>=` require `Int`. Errors are reported for the first failing check, left operand first: `invalid PHASE operand TOKEN`, or `type mismatch: LEFT OP RIGHT`.

**Permissions.** `allow write "p"` / `deny write "p"`, where `p` is an exact path or `base/**` (anything strictly under `base/`). A write must match at least one rule and no matching `deny`.

## Evaluation

The input and each proposal's output must match their schemas exactly: same keys, and values of the declared types. `require` checks run once against the input. For each proposal, up to `budget attempts`:

1. `invariant` checks run with no files staged.
2. Each write uses one call from the shared `budget calls`. Its path is checked against the rules and staged, then the `invariant` checks run again.
3. The `ensure` checks run on the final output and staged files.

The first proposal that passes everything is accepted. Otherwise each attempt is rolled back with a reason.

**Missing values.** An operand that has no value, such as a file that has not been written, makes its check **fail**, whatever the operator. In particular:

- `file["p"] != "x"` fails when `p` was not written. It does not hold.
- Any `invariant` that mentions `file[...]` fails on step 1, before the first write. A contract with such an invariant can never accept a proposal.

`==` and `!=` compare JSON values exactly. `<=` and `>=` compare as i64.

## Known holes in acl 0.1

The 0.1 checker accepts every contract below. Each is in [tests/accept](../tests/accept) with a `# hole:` comment. Marked `acl 0.2`, each is rejected with the error shown, except the file invariant, which 0.2 makes satisfiable ([tests/corpus.rs](../tests/corpus.rs), `v1_holes_are_closed_under_v2`).

| Contract | Effect in 0.1 | acl 0.2 |
|---|---|---|
| `file["p"]` where no `allow` rule permits `p` | The check can never pass | `file["p"] can never be written` |
| `invariant` over `file[...]` | Fails before the first write; the contract is unsatisfiable | Accepted: a missing file has a defined value |
| `file["p"] != …` for an unwritten file | Fails instead of holding | Holds |
| `ensure 1 == 1` as the only assertion | Meets the "at least one ensure" requirement vacuously | `vacuous assertion compares two literals` |
| `ensure output.x == output.x` | Always true | `assertion compares output.x with itself` |
| `allow` and `deny` on the same pattern | Every matching write is denied | `conflicting allow and deny` |
| Duplicate rules | Not reported | `duplicate rule` |
| `ensure modified_files >= N` with N above `budget calls` | Unsatisfiable | `bounds on modified_files cannot all hold` |

## acl 0.2

A contract opts in with `acl 0.2` as its first declaration. Without it, the 0.1 behaviour above applies byte for byte, so every existing contract, receipt and record is unchanged. `acl init SPEC --lang 0.2` generates a 0.2 contract.

**Tokens.** String literals are JSON strings and may contain spaces and escapes: `ensure output.message != "hello world"`. An unterminated string is an error.

**Optional file contents.** `file["p"]` has type `String?`. `==` and `!=` compare it with a `String` or another `String?`; `<=` and `>=` reject it. A file that has not been written is unequal to every string and equal to another unwritten file. So `file["p"] != "x"` holds when `p` was not written, and an invariant over a file can pass before the first write.

**Presence.** `PHASE exists file["p"]` holds when `p` was written; `PHASE absent file["p"]` holds when it was not. Both are allowed in `invariant` and `ensure`. In `acl check` output they render as `[phase, "exists", operand, ""]`.

**Soundness checks.** A 0.2 contract is rejected, with its line number, when:

| Condition | Error |
|---|---|
| A `file[...]` path is not allowed by any rule, or is denied | `file["p"] can never be written` |
| Two rules have the same mode and pattern | `duplicate rule` |
| An allow and a deny have the same pattern | `conflicting allow and deny` |
| A deny covers an allow entirely | `allow "a" is removed entirely by deny "d"` |
| A check compares two literals | `vacuous assertion compares two literals` |
| A check compares a term with itself | `assertion compares X with itself` |
| No `ensure` mentions an output, a file or `modified_files` | `no ensure constrains the proposal` |
| Literal bounds on one Int term exclude each other, or `modified_files` must exceed `budget calls` | `bounds on X cannot all hold` |
| An `invariant` requires `modified_files` above 0 | `fails before the first write` |
| `exists` or `absent` on something other than a file | `exists needs a file[...] operand` |

**Warnings** appear in the `warnings` array of `acl check` and do not fail the check: an input or output no rule mentions, and a deny that overlaps no allow. Fields that only a later revision constrains are legitimate. The Pulse Warden v1 contract, marked 0.2, warns that `combo_passed`, `output_tokens`, `combo_total` and `token_budget` are never checked: the gap its v2 revision closes.

**Bounds** are combined across all checks that compare an Int term with a literal (`==`, `<=`, `>=`, either side). They catch direct contradictions, not every unsatisfiable combination.

## Update validation

`acl validate-update` compares assertions in canonical form, for 0.1 and 0.2 alike: `a >= b` is `b <= a`, and the operands of `==` and `!=` are put in a fixed order. Reordering an assertion is therefore not read as removing it. The evidence's `added` list shows new assertions as written. A revision must keep the language version: moving a contract from 0.1 to 0.2 changes what its checks mean, so it needs a separately reviewed revision rather than an additive update.
