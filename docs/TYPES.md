# ACL proposal contracts: types and evaluation

This describes the type system of proposal contracts (`contract Name vMAJOR.MINOR { … }`) as implemented. The gate dialect (`gate Name v1`, `contract Name 0.1`) has no expressions and is not covered here. Source: [src/ast.rs](../src/ast.rs), [src/check.rs](../src/check.rs) and [src/eval.rs](../src/eval.rs).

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

## Known holes (fixed in acl 0.2)

The checker currently accepts every contract below. Each is in [tests/accept](../tests/accept) with a `# hole:` comment.

| Contract | Effect |
|---|---|
| `file["p"]` where no `allow` rule permits `p` | The check can never pass |
| `invariant` over `file[...]` | Fails before the first write; the contract is unsatisfiable |
| `file["p"] != …` for an unwritten file | Fails instead of holding |
| `ensure 1 == 1` as the only assertion | Meets the "at least one ensure" requirement vacuously |
| `ensure output.x == output.x` | Always true |
| `allow` and `deny` on the same pattern | Every matching write is denied |
| Duplicate rules | Not reported |
| `ensure modified_files >= N` with N above `budget calls` | Unsatisfiable |

`acl validate-update` compares assertions by their source tokens, so `input.a == output.n` and `output.n == input.a` count as different assertions. Planned for acl 0.2: `file[...]` typed as an optional string with defined results when the file is missing, plus `exists`/`absent`; reachability and permission checks; rejection of vacuous and impossible assertions; JSON string literals that can contain spaces; and semantic normalization of assertions in update validation. Contracts without the `acl 0.2` marker keep the behaviour described here, so existing records continue to replay.
