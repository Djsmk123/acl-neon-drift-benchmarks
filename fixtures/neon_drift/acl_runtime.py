#!/usr/bin/env python3
"""Minimal executable ACL prototype: deterministic post-generation artifact gate.
Not a general-purpose compiler or secure sandbox; runs trusted fixture Dart code.
"""
import argparse, hashlib, json, os, pathlib, re, shutil, subprocess, tempfile

ROOT=pathlib.Path(__file__).resolve().parent
ORACLE=ROOT/'oracle'/'logic_standalone.dart'

def sha(b): return hashlib.sha256(b).hexdigest()
def file_hashes(root):
    hashes={}
    for p in sorted(root.rglob('*')):
        if p.is_symlink():
            raise ValueError(f'symlinks forbidden: {p.relative_to(root)}')
        if p.is_file():
            hashes[p.relative_to(root).as_posix()]=sha(p.read_bytes())
    return hashes
def parse(path):
    tokens=[l.split() for l in path.read_text().splitlines() if l.strip()]
    if not tokens or len(tokens[0])!=3 or tokens[0][0]!='contract':
        raise ValueError('missing contract declaration')
    cfg={'name':tokens[0][1], 'version':tokens[0][2], 'allow':[], 'protect':[]}
    for t in tokens[1:]:
        if len(t)==3 and t[:2]==['allow','change']:cfg['allow'].append(t[2])
        elif len(t)==2 and t[0]=='protect':cfg['protect'].append(t[1])
        elif len(t)==4 and t[:3]==['require','logic','tests']:cfg['tests']=int(t[3])
        elif len(t)==2 and t[0]=='timeout':cfg['timeout']=int(t[1])
        elif t==['on','violation','reject']:cfg['reject']=True
        elif t==['on','success','commit']:cfg['commit']=True
        else:raise ValueError('unknown declaration: '+' '.join(t))
    if not all(k in cfg for k in ('tests','timeout','reject','commit')):raise ValueError('incomplete contract')
    if cfg['tests']!=14 or not 1<=cfg['timeout']<=60:raise ValueError('unsupported test count or timeout')
    for path in cfg['allow']+cfg['protect']:
        p=pathlib.PurePosixPath(path)
        if p.is_absolute() or '..' in p.parts:raise ValueError('unsafe path')
    if set(cfg['allow'])&set(cfg['protect']):raise ValueError('conflicting path declarations')
    return cfg

def logic(candidate,dart,timeout):
    with tempfile.TemporaryDirectory(prefix='acl-dart-') as td:
        work=pathlib.Path(td)
        shutil.copyfile(ORACLE,work/'acceptance.dart')
        shutil.copyfile(candidate/'lib/game.dart',work/'game.dart')
        try:
            p=subprocess.run([str(dart),'--disable-dart-dev',str(work/'acceptance.dart')],
              cwd=work,capture_output=True,text=True,timeout=timeout)
            lines=[l for l in p.stdout.splitlines() if re.match(r'^(PASS|FAIL) \d\d ',l)]
            return {'pass':sum(l.startswith('PASS ') for l in lines),'fail':sum(l.startswith('FAIL ') for l in lines),
                    'exit':p.returncode,'cases':lines, 'stderr':p.stderr.strip()}
        except subprocess.TimeoutExpired:
            return {'pass':0,'fail':0,'exit':124,'cases':[],'stderr':'test timeout'}

def gate(candidate, baseline, contract, dart):
    cfg=parse(contract)
    old, new=file_hashes(baseline),file_hashes(candidate)
    changes=sorted(k for k in set(old)|set(new) if old.get(k)!=new.get(k))
    errors=[]
    for k in changes:
        if k not in cfg['allow']:errors.append('unauthorized change: '+k)
    for k in cfg['protect']:
        if k not in old or old[k]!=new.get(k):errors.append('protected file changed or missing: '+k)
    for k in cfg['allow']:
        if k not in new:errors.append('required artifact missing: '+k)
    tests=logic(candidate,dart,cfg['timeout']) if 'lib/game.dart' in new else {'pass':0,'fail':0,'exit':1,'cases':[],'stderr':'missing game.dart'}
    if tests['exit'] or tests['pass']!=cfg['tests'] or tests['fail']:
        errors.append('logic test requirement failed')
    return {'contract':cfg['name']+'@'+cfg['version'],
      'contract_sha256':sha(contract.read_bytes()),'oracle_sha256':sha(ORACLE.read_bytes()),
      'artifact_sha256':sha(json.dumps(new,sort_keys=True).encode()),'changes':changes,
      'status':'REJECTED' if errors else 'VERIFIED_LOGIC_AND_FILES',
      'violations':errors,'logic':tests}

if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('candidate',type=pathlib.Path)
    p.add_argument('--baseline',type=pathlib.Path,required=True)
    p.add_argument('--contract',type=pathlib.Path,required=True)
    p.add_argument('--dart',type=pathlib.Path,required=True)
    p.add_argument('--receipt',type=pathlib.Path,required=True)
    p.add_argument('--commit',type=pathlib.Path,help='publish a verified candidate into a NEW directory; rejected candidates leave destination untouched')
    a=p.parse_args()
    r=gate(a.candidate.resolve(),a.baseline.resolve(),a.contract.resolve(),a.dart.resolve())
    if r['status']=='VERIFIED_LOGIC_AND_FILES' and a.commit:
        # Publish only on acceptance. Fail if target already exists.
        shutil.copytree(a.candidate,a.commit)
    a.receipt.write_text(json.dumps(r,indent=2)+'\n')
    print(r['status'])
    raise SystemExit(0 if r['status']=='VERIFIED_LOGIC_AND_FILES' else 1)
