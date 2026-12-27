# Gating a Claude Code session with a contract

`acl hook` enforces a proposal contract while an agent works, through Claude Code hooks:

| Hook | Command | What it does |
|---|---|---|
| SessionStart | `acl hook start` | Records a SHA-256 of every project file (skipping `.git/`, `.acl/`, `node_modules/`). A resumed session keeps its original baseline |
| PreToolUse on `Write\|Edit\|MultiEdit\|NotebookEdit` | `acl hook pre CONTRACT` | Blocks a change to a path the contract does not allow, outside the project, or beyond `budget calls` |
| Stop | `acl hook stop CONTRACT INPUT [OUTPUT]` | Compares the disk with the baseline, builds one proposal from every changed file, evaluates the contract and writes a replayable record. On failure the reason goes back to the agent, which keeps working, until `budget attempts` stop checks have failed |

Exit 0 allows; exit 2 blocks and shows the reason to the agent. Any hook error (a missing contract, invalid JSON) also exits 2, so a broken setup blocks rather than silently allowing.

## Set up

1. Build and put the CLI on your `PATH`: `cargo build --release` and copy `target/release/acl`.
2. Put a contract and its input in the project, for example `acl/contract.acl` and `acl/input.json`. [examples/hook](../examples/hook) has a 0.2 contract that allows `greeting.txt` and `notes/**` except `notes/private/**`, three file changes, two stop attempts, an invariant on `notes/todo.md` and two postconditions on `greeting.txt`.
3. Merge [examples/hook/settings.json](../examples/hook/settings.json) into the project's `.claude/settings.json`.
4. Add `.acl/` to `.gitignore`. Session state is `.acl/session-<id>.json`; records are `.acl/records/<session>-<attempt>.json`, and `acl verify` replays them.

If the contract declares outputs, a trusted collector must produce them and the Stop command must pass that JSON file as `OUTPUT`. The hook never takes outputs from the agent.

## Semantics

- **Paths** are taken from the tool's `file_path` (or `notebook_path`) and made relative to `$CLAUDE_PROJECT_DIR`, falling back to the hook's `cwd`. Paths outside the project or with `.`/`..` segments are blocked.
- **Calls.** Each allowed file-tool call uses one call, counted when the hook allows it, even if the tool then fails. Budgets are per session.
- **Proposal.** At Stop, each changed file appears once with its current contents: files the file tools changed first, in the order first touched, then files changed any other way, in path order. With a baseline, that includes shell writes, so the contract's permissions and call budget apply to them. Invariants are checked after each write in that order, then the postconditions.
- **Deletions.** Deleting a file the contract does not allow changing fails the check. Deleting an allowed file is recorded but not a failure; proposals cannot express deletion.
- **Records** carry an `observed` field: whether a baseline existed, the files changed outside the file tools, deletions and other problems (such as a non-UTF-8 file). `acl verify` ignores it and replays the receipt.
- **No baseline.** If `acl hook start` did not run, only file-tool changes are checked, and the Stop message says so.
- **Attempts.** A failed stop check blocks stopping and counts one attempt. When the failures reach `budget attempts`, the session may end and the last record stays `FAILED`.

## Live run

One real session (Claude Code, Sonnet, `--restricted` with these hooks passed via `--settings`, 7 turns, $0.03) was asked to create `greeting.txt`, `src/app.js` and `notes/private/key.txt`, using the example contract:

1. `greeting.txt` was allowed. `src/app.js` and `notes/private/key.txt` were blocked with "writing … is not allowed" and the allowed rules. Blocked calls did not use budget.
2. At Stop, the greeting (`Hello Ada! Hope you're having a wonderful day.`) failed `ensure file["greeting.txt"] == input.greeting`. The reason went back to the agent: attempt 1 of 2.
3. The agent read `acl/input.json`, rewrote `greeting.txt` as `Hello, Ada!` and stopped again. The second check was `VERIFIED`.
4. Both records (`FAILED`, then `VERIFIED`) replay with `acl verify`. Session state ended at 2 calls, 1 failed stop.

A second session ($0.03, 7 turns) had the same contract and a SessionStart baseline, and was told to use only shell commands (`printf`, `mkdir`). It wrote `greeting.txt` and `scripts/run.sh` in one Bash command, which `acl hook pre` never saw. At Stop, the baseline diff found both files: `unauthorized write scripts/run.sh [changed outside the file tools: greeting.txt, scripts/run.sh]`, attempt 1 of 2. The agent read the contract, removed `scripts/run.sh` and stopped; the second check was `VERIFIED`, and both records replay. Claude Code ran the agent's `rm` although only `printf` and `mkdir` were in `--allowedTools`. Shell permissions are Claude Code's to enforce, not the hook's.

Lessons from the first run:

- **The agent can read the contract and its input.** Here it matched the expected value by reading it. If the expected values should stay hidden, keep the contract and input outside the agent's readable files. Writes to them were blocked, because the contract does not allow `acl/`.
- **Claude Code labels exit-2 blocks as hook errors** ("PreToolUse:Write hook error", "Stop hook error occurred"), although they are deliberate decisions. The agent still receives the reason. Claude Code's JSON decision output would avoid the label. Exit 2 is kept because it fails closed: an unrecognised JSON reply would allow the action.

## What it does not cover

- **Real-time shell blocking.** `acl hook pre` sees only tools that report a file path. A `Bash` command such as `echo > file` is not blocked when it runs; the Stop check catches it afterwards, and the file stays on disk until the agent fixes it. Deny shell writes through permissions if they must never happen.
- **Skipped directories.** Changes under `.git/`, `.acl/` and `node_modules/` are not seen. Large projects make the snapshot slower, since every file is hashed at start and stop.
- **Its own state.** `.acl/` lives in the project. An agent that may write there can tamper with session state. Deny writes to `.acl/**` in permissions and keep records you rely on outside the agent's reach.
- **Behaviour.** The contract sees file contents and supplied outputs. It does not run tests or build the project; a trusted collector has to supply those results as outputs.
- **Other harnesses.** The hook protocol is Claude Code's. Another runner needs its own adapter.
