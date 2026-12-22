"""Local synthetic diagnostics. Never authorizes a human speech or microphone gate."""
from pathlib import Path
from uuid import uuid4
import hashlib
import json
import re
import sys
import time
import wave
import numpy as np
from tools.speech import Session,normalize,recognizer


def words(s):
    return re.findall(r"\d+(?:\.\d+)?|[a-z]+",normalize(s))


def measures(s):
    return [w for w in words(s) if w[0].isdigit() or w in ('mm','cm','m','in')]


def distance(a,b):
    row=list(range(len(b)+1))
    for i,x in enumerate(a):
        nex=[i+1]
        for j,y in enumerate(b):
            nex.append(min(row[j]+(x!=y),row[j+1]+1,nex[-1]+1))
        row=nex
    return row[-1]


def report(folder,model):
    start=time.perf_counter()
    trials=[]
    for record in json.loads((folder/'manifest.json').read_text()):
        path=folder/record['file']
        if hashlib.sha256(path.read_bytes()).hexdigest()!=record['sha256'] or record['source']!='synthetic':
            raise ValueError('Invalid synthetic source')
        with wave.open(str(path),'rb') as f:
            if (f.getframerate(),f.getsampwidth(),f.getnchannels())!=(16000,2,1):
                raise ValueError('Expected PCM16 mono 16kHz')
            pcm=np.frombuffer(f.readframes(f.getnframes()),dtype='<i2').astype(np.float32)/32768
        session=Session(model)
        emitted=[]
        stamp=time.perf_counter()
        for i in range(0,len(pcm),1600):
            event=session.feed(pcm[i:i+1600])
            if event['text'] and (not emitted or event['text']!=emitted[-1]['text']):
                emitted.append({**event,'compute_ms':1000*(time.perf_counter()-stamp)})
            if event['final'] or event['stop']:
                break
        if not event['final'] and not event['stop']:
            event=session.finish()
        reference=' '.join(record['transcript'])
        actual=event['text']
        trials.append(dict(file=record['file'],kind=record['kind'],reference=reference,event=event,
                           partials=emitted,reference_words=len(words(reference)),errors=distance(words(reference),words(actual)),
                           expected_measures=measures(reference),actual_measures=measures(actual),
                           measures_correct=measures(reference)==measures(actual),labels=record['labels']))
    commands=[t for t in trials if t['kind']=='command']
    measured=[t for t in commands if t['expected_measures']]
    summary=dict(files=len(trials),commands=len(commands),seconds=time.perf_counter()-start,
                 normalized_command_wer=sum(t['errors'] for t in commands)/sum(t['reference_words'] for t in commands),
                 normalized_exact=sum(t['errors']==0 for t in commands),measured_commands=len(measured),
                 matching_measure_sequences=sum(t['measures_correct'] for t in measured),
                 stops=sum(t['event']['stop'] for t in trials if t['kind']=='stop'),
                 false_stops=sum(t['event']['stop'] for t in trials if t['kind']!='stop'),
                 silence_clear=all(not t['event']['text'] for t in trials if t['kind']=='silence'))
    out=folder/('worker-'+uuid4().hex[:10]+'.json')
    out.write_text(json.dumps(dict(summary=summary,trials=trials),indent=2)+'\n')
    print(out,summary,flush=True)
    return summary


if __name__=='__main__':
    if len(sys.argv)<2:
        raise SystemExit('Supply synthetic fixture folders')
    engine=recognizer()
    results=[report(Path(path),engine) for path in sys.argv[1:]]
    if any(r['files']!=46 or r['stops']!=5 or r['false_stops'] or not r['silence_clear']
           or r['matching_measure_sequences']!=r['measured_commands'] for r in results):
        raise SystemExit('Synthetic speech diagnostics failed')
