#!/usr/bin/env python3
"""Paired acceptance and injected regression test. Same candidate per arm."""
from pathlib import Path
import argparse, json, shutil, hashlib
from acl_runtime import gate, logic, file_hashes

ROOT=Path(__file__).resolve().parent
parser=argparse.ArgumentParser()
parser.add_argument('--dart',type=Path,required=True)
parser.add_argument('--out',type=Path,default=ROOT/'results'/'run')
a=parser.parse_args()
dart=a.dart.resolve()
out=a.out.resolve()
out.mkdir(parents=True,exist_ok=False)
# Pre-generation scaffold: only original brief and original package manifest.
scaffold=out/'scaffold'; scaffold.mkdir()
for name in ('BRIEF.md','pubspec.yaml'):
    shutil.copy2(ROOT/'baseline'/name,scaffold/name)
reference=ROOT/'baseline'
cases=[
    ('clean',None,None),
    ('lane_overflow', 'if (!paused && !gameOver && lane < 2) lane++;','if (!paused && !gameOver) lane++;'),
    ('pause_regression','if (paused || gameOver) return;','if (gameOver) return;'),
    ('collision_regression','if (object.z <= 0 && object.lane == lane) {','if (object.z <= 0) {'),
    ('seed_regression','_random = Random(seed);','_random = Random(42);'),
    ('manifest_change',None,None),
]
rows=[]
for name,old,new in cases:
    candidate=out/name/'candidate'
    shutil.copytree(reference,candidate)
    if old:
        p=candidate/'lib/game.dart'; s=p.read_text(); assert s.count(old)==1
        p.write_text(s.replace(old,new))
    if name=='manifest_change':
        p=candidate/'pubspec.yaml'
        p.write_text(p.read_text().replace('version: 1.0.0+1','version: 2.0.0+1'))
    # Baseline uses the same artifact, accepts everything without an automatic gate.
    baseline_commit=out/name/'prompt_only_output'; shutil.copytree(candidate,baseline_commit)
    observed=logic(baseline_commit,dart,20)
    # ACL verifies that exact same candidate. Only publish on success.
    receipt=gate(candidate,scaffold,ROOT/'contract/game.acl',dart)
    destination=out/name/'acl_output'
    if receipt['status']=='VERIFIED_LOGIC_AND_FILES':
        shutil.copytree(candidate,destination)
    # A repeat verifies deterministic receipt fields. Exclude stderr (paths could vary for compile errors).
    repeat=gate(candidate,scaffold,ROOT/'contract/game.acl',dart)
    assert receipt==repeat, f'nonidentical receipts: {name}'
    (out/name/'receipt.json').write_text(json.dumps(receipt,indent=2)+'\n')
    (out/name/'posthoc_baseline_tests.json').write_text(json.dumps(observed,indent=2)+'\n')
    row={'case':name,'tests_passed':observed['pass'],'tests_failed':observed['fail'],
         'baseline_published':True,'acl_published':destination.exists(),
         'acl_status':receipt['status'],'violations':receipt['violations'],
         'repeat_receipt_equal':True}
    rows.append(row)
    print(json.dumps(row),flush=True)
(out/'summary.json').write_text(json.dumps(rows,indent=2)+'\n')
