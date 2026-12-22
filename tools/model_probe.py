"""Compare local constrained decoding on development cases only."""
import json
import time
import urllib.request
from pathlib import Path
from uuid import uuid4

MODEL = 'qwen2.5-coder:7b'
SYSTEM = Path('fixtures/model/system.txt').read_text()
FORMAT = {'type':'array','items':{'type':'string'},'minItems':1,'maxItems':16}
DEV = [
 ('Create a sphere named sun, diameter 50 mm.', [['ellipsoid','sun','50','50','50']]),
 ('Add box pad 40 by 30 by 2 mm and cylinder key diameter 8 height 6 mm centered at (0,0,4) mm.', [['box','pad','40','30','2'],['cylinder','key','8','8','6'],['move','key','0','0','4']]),
 ('Create a cylinder called drum.', [['clarify']])
]


def probe(prompt, expected, temperature):
    data=dict(model=MODEL,stream=True,format=FORMAT,options=dict(num_ctx=2048,num_predict=256,temperature=temperature,seed=23),
              messages=[dict(role='system',content=SYSTEM),dict(role='user',content=json.dumps(dict(parts=[],request=prompt)))])
    start=time.perf_counter()
    result={'request':data,'expected':expected,'chunks':[],'correct':False}
    try:
        opener=urllib.request.build_opener(urllib.request.ProxyHandler({}))
        req=urllib.request.Request('http://127.0.0.1:11434/api/chat',json.dumps(data).encode(),{'Content-Type':'application/json'})
        with opener.open(req,timeout=60) as response:
            text=''
            for line in response:
                record=json.loads(line)
                elapsed=(time.perf_counter()-start)*1000
                result['chunks'].append([elapsed,record])
                text+=record['message']['content']
                if text:result.setdefault('first_token_ms',elapsed)
                if text.count(chr(34))>=2:result.setdefault('first_step_ms',elapsed)
                if record['done']:
                    result['output']=[step.split() for step in json.loads(text)]
                    result['correct']=result['output']==expected
                    break
    except Exception as error:
        result['error']=str(error)
    return result


if __name__=='__main__':
    directory=Path('reports/M13A')/('development-'+uuid4().hex[:10])
    directory.mkdir(parents=True)
    print(directory,flush=True)
    (directory/'format.json').write_text(json.dumps(FORMAT))
    for i,(prompt,expected) in enumerate(DEV):
        for t in ([0,0.2] if i%2==0 else [0.2,0]):
            trial=probe(prompt,expected,t)
            (directory/f'{i}-{t}.json').write_text(json.dumps(trial,indent=2)+'\n')
            print(i,t,{k:v for k,v in trial.items() if k not in ('request','chunks','expected')},flush=True)
