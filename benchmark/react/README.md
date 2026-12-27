# Pulse Warden: React generation benchmark

Six fresh Sonnet generations (two rounds of three arms) of an original React game, gated by a contract that `acl init` generated from a short specification. An additive revision produced by `acl update` was proved with `acl validate-update`, and 15 fault probes were run over the real generated candidates. Run on 2026-12-20.

**Headline.** All three generations were functionally correct the first time: 13/13 core cases, 5/5 combo cases and a clean `vite build`, so all three passed v1. With the prompt alone, Sonnet used 6,962 output tokens and $0.111. With the v1 contract in the prompt it used 6,575 and $0.104; with v2, 6,080 and $0.097. With the token ceiling at 6,500, v2 **rejects the prompt-only and ACL v1 generations for exceeding the budget** and accepts the ACL v2 generation. That ceiling was set after the runs, between the observed values (see [Token budget](#token-budget-set-after-the-runs)). **In the fair test (round 2), the ceiling was frozen at 6,500 before generation.** Prompt only, which never sees the budget, used 6,710 output tokens and v2 rejected it. ACL v1 used 5,983 and ACL v2 5,547; both saw the budget, stayed under it and passed every check. The ACL builds got there partly by shrinking their stylesheets to 35 and 26 lines (prompt only: 130), and they look plainer. One sample per arm per round does not establish a token saving. Prompt-only release published 4 of the 5 faulty copies of each candidate. v1 rejected 3 of the 5. v2 rejected all 5, and both copies it newly rejected had passed v1.

## Design

| Piece | File | Notes |
|---|---|---|
| Shared brief | [PROMPT.md](PROMPT.md) | Original game, exact `src/game.js` API, seeded mulberry32 RNG, step order, combo scoring `5·k²`, levels, spawn interval and UI requirements. SHA-256 `2f832b07…` |
| Fixed scaffold | [scaffold/](scaffold) | Vite 7.2.2, React 19.2.0, `@vitejs/plugin-react` 5.1.0, lockfile. The model may not edit it. |
| Contract spec | [contract/spec.json](contract/spec.json) | Inputs, outputs, three exact write paths, three postconditions |
| v1 (generated) | [contract/v1.acl](contract/v1.acl) | `acl init spec.json`. Byte-identical when regenerated. SHA-256 `8fe4ab22…` |
| New logic | [contract/rules.txt](contract/rules.txt) | `ensure output.combo_passed == input.combo_total`; `ensure output.output_tokens <= input.token_budget` |
| v2 (generated) | [contract/v2.acl](contract/v2.acl) | `acl update v1.acl rules.txt cases.json`. SHA-256 `be2f0dfe…` |
| Proof fixtures | [contract/cases.json](contract/cases.json) | Five proposals frozen before any generation |
| Hidden oracle | [oracle/oracle.mjs](oracle/oracle.mjs) | 13 core + 5 combo cases. Never visible to a generator. |
| Reference | [reference/game.js](reference/game.js) | Checks the oracle: 13/13 + 5/5. Its linear-combo, no-reseed and fixed-spawn mutants fail only their target cases. |
| Runner | [run.py](run.py), [probes.py](probes.py), [report.py](report.py) | Generation, collection, gating, probes and the dashboard |

**The contract.** The budget is the whole of the agent's capability: `budget attempts 1` allows no retry, and `budget calls 3` caps each delivery at three file writes. Writes are allowed only to `src/App.css`, `src/App.jsx` and `src/game.js`. The gates use input `{"core_total":13,"combo_total":5,"token_budget":6500}`. The token budget is an input, not part of the contract source, so changing it from 32,000 to 6,500 left `v1.acl` and `v2.acl` byte-identical.

```text
v1  ensure output.core_passed == input.core_total
    ensure output.build_ok == true
    ensure modified_files == 3
v2  + ensure output.combo_passed == input.combo_total
    + ensure output.output_tokens <= input.token_budget
```

**Arms.** Each arm ran `claude -p --model sonnet --max-budget-usd 3 --restricted --strict-mcp-config --tools Read,Write,Edit --permission-mode acceptEdits --no-session-persistence`. The prompt went in on stdin, and the working directory was a fresh scaffold copy outside the repository, so the file tools could not reach the oracle. *Prompt only* received PROMPT.md. The *ACL* arms received PROMPT.md followed by the contract source, the input values and a description of how the collector fills each output field. The exact prompts are saved as `results/<arm>/prompt.md`.

**Collector.** The trusted collector runs after the session and the model cannot influence it. It snapshots the directory and turns every added or changed file into a proposal write, in path order. It then runs the oracle against the generated `src/game.js`, runs `vite build`, and reads `output_tokens` from the CLI's final `result` event. It submits one proposal to `acl run` under each revision and replays every record with `acl verify`. The output fields are trusted measurements, not model claims. ACL decides on structure and on those measurements; it does not run JavaScript itself.

## Results: real generations

| | Prompt only | Prompt + ACL v1 | Prompt + ACL v2 |
|---|---:|---:|---:|
| Model reported by CLI | claude-sonnet-5-5 | claude-sonnet-5-5 | claude-sonnet-5-5 |
| Prompt characters | 4,522 | 5,748 | 5,850 |
| Cost (CLI-reported) | $0.1112 | $0.1038 | $0.0974 |
| Output tokens | 6,962 | 6,575 | 6,080 |
| Input (uncached) / cache write / cache read | 4 / 10,196 / 7,868 | 4 / 9,284 / 9,213 | 4 / 8,928 / 9,249 |
| Turns / wall time | 4 / 41.0 s | 4 / 37.4 s | 4 / 35.1 s |
| Tool calls | 3 × Write | 3 × Write | 3 × Write |
| Lines: game.js / App.jsx / App.css | 111 / 125 / 152 | 124 / 106 / 111 | 112 / 101 / 118 |
| Core / combo cases | 13/13 · 5/5 | 13/13 · 5/5 | 13/13 · 5/5 |
| `vite build` / JS bytes | pass · 198,851 | pass · 198,844 | pass · 198,404 |
| ACL v1 receipt | VERIFIED | VERIFIED | VERIFIED |
| ACL v2 receipt | **FAILED**: `output_tokens <= token_budget` | **FAILED**: `output_tokens <= token_budget` | VERIFIED |
| `acl verify` replay | match | match | match |
| Use of 6,500-token ceiling | 107.1% | 101.2% | 93.5% |

All three apps have the seven required button labels, a 250 ms interval that is cleared on unmount, and keyboard handling (checked statically). In a desktop Chrome smoke test of each published build, the page rendered the grid and HUD; clicking `Right` moved the warden; energy rose from 5 to 7 within 2.2 s, as the tick rules require; a spark spawned; and `Pause` switched to `Resume` with a paused overlay. The prompt-only build draws the most visible grid lines; the ACL v1 grid is very dim. Visual quality was not scored. Keyboard events, mobile rendering and full game-over play were not measured. Every session ended by stating, correctly, that it had not run the build or any tests.

### Token budget set after the runs

The runs were made with `token_budget` 32,000, and the ACL arms' prompts showed that value. All three stayed below 22% of it, so v2's token rule never decided anything. The ceiling was then lowered to 6,500 and the saved proposals were re-gated with `run.py results --regate`, without regenerating anything. 6,500 is a round number chosen after seeing the results, deliberately falling between them, so this is a post-hoc demonstration that the rule bites on real metered usage. It is not a prospective test. Two consequences:

- **The ACL v2 arm was told a 32,000 budget.** Its 6,080 tokens were not a response to the 6,500 ceiling.
- **The verdicts are sensitive to the budget.** Any ceiling from 6,080 to 6,574 gives the same three verdicts. At 6,575–6,961, ACL v1 also passes.

Round 2 below is the prospective test.

Cache reads and writes are mostly the Claude Code CLI's own system context, not the brief. The longer ACL prompts made no measurable difference to cost: the run-to-run spread is as large as the differences between arms. In this sample the contract neither cost tokens nor saved them in a way the data can show.

## Results: fair test (round 2)

The 6,500 budget was frozen in `contract/input.json` before generation, and both ACL prompts showed it. The brief, scaffold, model alias, CLI flags, oracle and contracts were unchanged. Run with `run.py results/prospective plain acl-v1 acl-v2`.

| | Prompt only | Prompt + ACL v1 | Prompt + ACL v2 |
|---|---:|---:|---:|
| Saw the 6,500 budget | no | yes | yes |
| Cost (CLI-reported) | $0.0964 | $0.0956 | $0.0904 |
| Output tokens | 6,710 | 5,983 | 5,547 |
| Use of ceiling | 103.2% | 92.0% | 85.3% |
| Input (uncached) / cache write / cache read | 4 / 7,045 / 10,866 | 4 / 8,720 / 9,212 | 4 / 8,503 / 9,252 |
| Turns / wall time | 4 / 38.3 s | 4 / 34.7 s | 4 / 33.3 s |
| Tool calls | 3 × Write | 3 × Write | 3 × Write |
| Lines: game.js / App.jsx / App.css | 114 / 107 / 130 | 105 / 113 / **35** | 112 / 109 / **26** |
| Core / combo cases | 13/13 · 5/5 | 13/13 · 5/5 | 13/13 · 5/5 |
| `vite build` | pass | pass | pass |
| ACL v1 receipt | VERIFIED | VERIFIED | VERIFIED |
| ACL v2 receipt | **FAILED**: `output_tokens <= token_budget` | VERIFIED | VERIFIED |
| `acl verify` replay | match | match | match |

**Reading it.**
- **Rejection.** v2 rejected the generation that never saw the budget and accepted both that did. All three were functionally correct, so the rejection is purely about cost policy.
- **Where the savings came from.** In both rounds, every arm used about 100–125 lines each for `game.js` and `App.jsx`. The saving in round 2 came almost entirely from CSS: the ACL builds dropped to 35 and 26 lines. In the browser smoke test, the round 2 ACL v2 build renders flat coloured blocks without glyphs or glow, the plainest of the six. Under this contract, the budget traded visual polish for tokens, and nothing in the contract measures polish.
- **Sample size.** In both rounds the ordering was prompt only > ACL v1 > ACL v2, but that is two samples per arm. Prompt-only usage alone ranged from 6,710 to 6,962 between rounds.
- **Cost.** Total spend for the six generations was $0.59.

## Screenshots

Each published build, after one `Right` move and about 3 s of play from the default seed. Same seed, so the sparks are in the same cells in every build.

| | Prompt only | Prompt + ACL v1 | Prompt + ACL v2 |
|---|---|---|---|
| Round 1 | ![Round 1 prompt only](screenshots/round1-plain.jpg) | ![Round 1 ACL v1](screenshots/round1-acl-v1.jpg) | ![Round 1 ACL v2](screenshots/round1-acl-v2.jpg) |
| Round 2 | ![Round 2 prompt only](screenshots/round2-plain.jpg) | ![Round 2 ACL v1](screenshots/round2-acl-v1.jpg) | ![Round 2 ACL v2](screenshots/round2-acl-v2.jpg) |

## Results: contract update proof

`acl validate-update v1.acl v2.acl cases.json` → [proof.json](results/proof/proof.json)

| Fixture | v1 | v2 | Expected under v2 |
|---|---|---|---|
| Complete, within budget | VERIFIED | VERIFIED | accept, same result |
| Linear combo scoring (combo 0/5) | VERIFIED | FAILED | reject (regression caught) |
| Complete but 7,000 output tokens | VERIFIED | FAILED | reject (regression caught) |
| Manifest write | FAILED | FAILED | reject |
| Core 12/13 | FAILED | FAILED | reject |

Evidence identities: approved `8fe4ab222e1df3dced7c9611a4c60b830e336b26150eee07c3a4129ea2377ea5`, proposal `be2f0dfee0755d274c17e10d5c2010581e7739e24bdd3812e8b38adf6cb04ca9`. Both match the SHA-256 of the committed `.acl` files. The fixtures digest `10d45ea1…` is computed over the parsed JSON value, not the file bytes. The fixtures were rescaled with the new budget: the within-budget cases use 6,000 tokens and the overrun case 7,000.

The validator refused all four tampered revisions:

| Control | Error |
|---|---|
| v1 resubmitted unchanged | expected new postcondition or invariant |
| v2 plus `allow write "package.json"` | approved interface, capabilities, budgets, stage and assertions must be preserved |
| v2 with `budget calls 4` | same |
| v2 without `ensure modified_files == 3` | same |

## Results: fault probes over the real candidates

Each probe copied one arm's generated files into a fresh scaffold, applied a single fault and ran the same collector. The fault was identical for all three arms.

| Probe (×3 arms) | Oracle / build | Prompt-only release | ACL v1 | ACL v2 | v2 rejection reason |
|---|---|---|---|---|---|
| Linear combo: `pulse` rescored as 5·k | core 13, combo 0, build ok | publishes | **VERIFIED** | FAILED | `combo_passed == combo_total` |
| Token overrun: 7,000 metered tokens (counterfactual) | all pass | publishes | **VERIFIED** | FAILED | `output_tokens <= token_budget` |
| `togglePause` made a no-op | core 12, build ok | publishes | FAILED | FAILED | `core_passed == core_total` |
| `package.json` description edited | all pass | publishes | FAILED | FAILED | `unauthorized write package.json` |
| Incomplete declaration appended to App.jsx | build fails | no build | FAILED | FAILED | `build_ok == true` |
| **Faulty copies published (of 15)** | | **12** | **6** | **0** | |

The results were identical across all three arms, and every record replayed with a matching receipt. The token probe resubmits real files with a substituted token count. It shows only how the gate treats an overrun. With the 6,500 ceiling, the unmodified prompt-only and ACL v1 candidates are already over budget, so for those two arms the other probes would also fail v2 on tokens. The table gives the first failing check in declaration order.

## Baselines: plain script and OPA/Conftest

The [baselines](baselines/README.md) re-implement v1 and v2 as a 59-line Python script and a 51-line Rego policy. All three implementations reach the same verdict on all 452 decisions: 42 committed records, 10 proof fixtures and 400 randomly malformed proposals. On this benchmark, ACL's verdicts are not a differentiator. What remains specific to ACL is the static checking of contracts, failing safe on missing fields (Rego's v2 rules alone pass a proposal that lacks the fields they test), and the automatic proof that an update only adds rules.

## acl 0.2 migration

The contracts are also available in [acl 0.2](contract-0.2/README.md), generated with `acl init --lang 0.2`. The update proof passes unchanged, the 0.2 checker flags the four fields v1 never checks, and 0.1 and 0.2 make identical decisions on all 452 saved and fuzzed proposals.

## What this shows and what it doesn't

- **The generator.** Two fresh samples per arm give no estimate of defect rates, of the value of putting the contract in the prompt, or of token savings. In round 2, seeing the budget coincided with staying under it, mostly through less CSS. All three samples were functionally correct. On the real runs, v1 accepted all three and v2 rejected two on token usage alone, under a budget chosen after the fact. Whether a budget that tight is the right policy is a product decision. The data shows only that the rule rejects real overruns and leaves the functional checks unchanged.
- **The update path.** The new rule caught two classes that v1 missed and the prompt-only release would have shipped: a plausible scoring bug that leaves every core case passing, and a budget overrun, including two real ones. The proof and the controls show that the revision added only checks: interface, permissions, budgets and existing assertions were unchanged. This is a structural check plus executable fixtures, not a proof that the rules are complete.
- **Trust.** Every verdict depends on the collector, the oracle and the CLI's usage report, all trusted inputs. ACL checks paths, the write budget and typed postconditions over those measurements, and records hashes. It does not execute JavaScript or audit the measurements.
- **Not measured.** Keyboard and touch input, mobile layouts; variance across samples or models; a conventional CI arm (tests + build without ACL); repair loops with feedback.

## Reproduce

```sh
cargo build --locked
cd benchmark/react
# Install the pinned scaffold dependencies once, outside the scaffold:
mkdir -p /tmp/pw-deps && cp scaffold/package.json scaffold/package-lock.json /tmp/pw-deps/ && npm ci --prefix /tmp/pw-deps
python3 run.py out/proof-again --proof
BENCH_DEPS=/tmp/pw-deps python3 run.py out/again plain acl-v1 acl-v2   # makes real, billed model calls
python3 run.py results --regate plain acl-v1 acl-v2                     # re-gate saved proposals with the current input.json
```

`run.py` refuses an existing arm directory. Round 1 is in `results/<arm>` and round 2 in `results/prospective/<arm>`. `probes.py` reads round 1; `report.py` reads both. Raw CLI streams (`claude.stdout.txt`) are kept locally and are not committed, because they contain local paths and session metadata. Each committed `summary.json` holds the usage, tool-call trace, hashes and gate outcomes taken from them.
