"""Only local Ollama is allowed for this checkpoint."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import urllib.request
from tools import gate, m01, model_probe

MODEL=model_probe.MODEL
WEIGHTS='60e05f2100071479f596b964f89f510f057ce397ea22f2833a0cfe029bfc2463'


def build():
    return m01.command(['cargo','build','-p','nitro-host','--example','trial','--release','--offline','--locked'])


def smoke():
    checks=m01.command(['cargo','test','-p','nitro-host','--test','model','--offline','--locked'])
    if '8 passed; 0 failed; 0 ignored' not in checks['stdout']:
        raise gate.GateError('Missing streaming fault checks')
    return checks


def local(path,body=None):
    req=urllib.request.Request('http://127.0.0.1:11434/api/'+path,None if body is None else json.dumps(body).encode(),{'Content-Type':'application/json'})
    with urllib.request.build_opener(urllib.request.ProxyHandler({})).open(req,timeout=90) as res:
        return json.load(res)


def card(out):
    spec=local('show',{'model':MODEL})
    path=Path(next(line[5:] for line in spec['modelfile'].splitlines() if line.startswith('FROM ')))
    if path.name!='sha256-'+WEIGHTS or 'Apache License' not in spec['license']:
        raise gate.GateError('Model license or weight pin mismatch')
    with path.open('rb') as f:
        if hashlib.file_digest(f,'sha256').hexdigest()!=WEIGHTS:
            raise gate.GateError('Incorrect model file digest')
    data={'model':MODEL,'details':spec['details'],'license':spec['license'],'bytes':path.stat().st_size,'sha256':WEIGHTS,
          'gpu':subprocess.check_output(['nvidia-smi','--query-gpu=name,driver_version,memory.total,temperature.gpu,power.draw','--format=csv'],text=True),
          'version':local('version'),'before':local('ps')}
    gate.atomic_json(out/'card.json',data)
    return data


def resources(pid):
    model=next(m for m in local('ps')['models'] if m['name']==MODEL)
    rss={}
    for p in Path('/proc').glob('[0-9]*'):
        try:
            if int(p.name)==pid or (p/'comm').read_text().strip()=='ollama':
                rss[p.name]=int((p/'status').read_text().split('VmRSS:')[1].split()[0])*1024
        except (OSError,IndexError):
            continue
    return {'resident_bytes':rss,'model_vram':model['size_vram'],'model_bytes':model['size']}


def compare(out):
    for i,(text,expected) in enumerate(model_probe.DEV):
        for temp in ([0,0.2] if i%2==0 else [0.2,0]):
            trial=model_probe.probe(text,expected,temp)
            gate.atomic_json(out/f'dev-{i}-{temp}.json',trial)
            if not trial['chunks'] or not trial['chunks'][-1][1]['done']:
                raise gate.GateError('Development stream incomplete')


def benchmark(folder):
    scores=gate.read_json(folder/'scores.json')
    clock=gate.read_json(folder/'model-clock.json')
    passed=sum(n>=9 for n in scores.values())
    if len(scores)!=30 or passed<27 or not 0<clock['preview']<1000 or not clock['preview']<clock['finished']<2000:
        raise gate.GateError('Model accuracy or typed display latency failed')
    return {'metrics':[gate.metric('correct_cases',passed,'cases',27,'>='),
        gate.metric('typed_preview',clock['preview'],'ms',1000,'<='),
        gate.metric('typed_final',clock['finished'],'ms',2000,'<=')]}
