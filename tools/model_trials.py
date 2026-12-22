"""Frozen local trial driver. No model-generated success labels."""
from pathlib import Path
import hashlib
import json
import math
import subprocess
import uuid


def correct(trial, expected, assembly):
    result=trial.get('result')
    if expected=='clarify':
        return result=='clarify' and not trial['previews']
    if not isinstance(result,dict):
        return False
    if assembly and (len(trial['previews'])<2 or trial['previews'][0][0]>=trial['total_ms']):
        return False
    layers=result['scene']['objects']
    if set(layers)!={p[0] for p in expected}:
        return False
    for name,shape,x,y,z,*pos in expected:
        obj=layers[name]
        if obj['geometry']['recipe']!=shape:
            return False
        mesh=result['meshes'][obj['mesh_hash']]
        points=mesh['positions']
        if not mesh['indices'] or not points:
            return False
        a,b,c=pos or [0,0,0]
        for axis,(extent,center) in enumerate(zip((x,z,y),(a,c,-b))):
            shift=[obj['transform'][0],obj['transform'][2],-obj['transform'][1]][axis]
            coords=[p[axis]*1000+shift for p in points]
            if not all(math.isclose(u,v,abs_tol=1e-5) for u,v in zip((min(coords),max(coords)),(center-extent/2,center+extent/2))):
                return False
    return True


def evaluate(folder=None):
    path=Path('fixtures/model/frozen.json')
    digest=hashlib.sha256(path.read_bytes()).hexdigest()
    if digest!=Path('fixtures/model/frozen.sha256').read_text().split()[0]:
        raise ValueError('Changed trial set')
    groups=json.loads(path.read_text())
    cases=[(k,i,*case) for k in ['creates','relative','units','assemblies','corrections'] for i,case in enumerate(groups[k])]
    assert len(cases)==30
    out=Path(folder) if folder else Path('reports/M13A')/('trials-'+uuid.uuid4().hex[:10])
    out.mkdir(parents=True,exist_ok=folder is not None)
    print(out,flush=True)
    proc=subprocess.Popen(['target/release/examples/trial'],text=True,stdin=subprocess.PIPE,stdout=subprocess.PIPE)
    scores={f'{k}-{i}':0 for k,i,*_ in cases}
    try:
        for r in range(10):
            for position,(k,i,prompt,initial,expected) in enumerate(cases[::1 if r%2==0 else -1]):
                key=f'{k}-{i}'
                proc.stdin.write(json.dumps(dict(prompt=prompt,initial=initial,seed=r+23))+'\n')
                proc.stdin.flush()
                trial=json.loads(proc.stdout.readline())
                if folder and position%5==0:
                    from tools.m13a import resources
                    trial['resources']=resources(proc.pid)
                trial['correct']=correct(trial,expected,k=='assemblies')
                scores[key]+=int(trial['correct'])
                trial['expected']=expected
                trial['frozen_sha256']=digest
                (out/f'{key}-{r}.json').write_text(json.dumps(trial)+'\n')
                print(r,key,trial['correct'],round(trial['total_ms']),trial.get('error',''),flush=True)
    finally:
        proc.stdin.close()
        proc.wait()
    (out/'scores.json').write_text(json.dumps(scores,indent=2)+'\n')
    print(scores)
    if sum(v>=9 for v in scores.values())<27:
        raise ValueError('Accuracy gate failed')


if __name__=='__main__':
    evaluate()
