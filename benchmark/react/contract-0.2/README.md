# Pulse Warden contracts in acl 0.2

The same contracts as [../contract](../contract), migrated to acl 0.2. The 0.1 files and every record made with them stay unchanged.

**Generated, not hand-edited.** `acl init spec.json --lang 0.2` and `acl update v1.acl rules.txt cases.json` produce [v1.acl](v1.acl) and [v2.acl](v2.acl). Apart from the leading `acl 0.2` line they are byte-identical to the 0.1 contracts.

**Update proof.** `acl validate-update v1.acl v2.acl cases.json` passes with the same fixture verdicts as 0.1 ([update-evidence.json](update-evidence.json)). The good fixture is accepted before and after; the linear-combo and 7,000-token fixtures pass v1 and fail v2; the two others fail both. A revision that mixes versions (0.1 v1 → 0.2 v2) is refused: `language version must be preserved`.

**New warnings.** Checked under 0.2, v1 warns that `combo_total`, `token_budget`, `combo_passed` and `output_tokens` are never checked. That is exactly the gap v2 closes. v2 has no warnings.

**Same decisions.** [migrate.py](migrate.py) runs both versions on every committed record, the proof fixtures and 400 seeded malformed proposals, comparing status, trace, call count and result digest:

| Cases | Decisions | Identical |
|---|---:|---:|
| Committed records | 42 | 42 |
| Proof fixtures | 10 | 10 |
| Malformed proposals | 400 | 400 |

Identical decisions are expected: these contracts use no `file[...]` checks, which is where 0.2 semantics differ from 0.1. The migration therefore changes what the checker reports about the contracts, not what they accept.

```sh
cargo build --locked                      # from the repo root
python3 benchmark/react/contract-0.2/migrate.py 200
```
