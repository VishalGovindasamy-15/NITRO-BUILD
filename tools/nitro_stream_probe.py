"""Streaming WAV comparison adapted from sherpa-onnx online-decode-files.py."""
import hashlib
import json
from pathlib import Path
import re
import sys
import time
import uuid
import wave

import numpy as np
import sherpa_onnx


def recognizer():
    folder=Path('.cache/asr')
    parts={k:str(folder/f'{k}-epoch-99-avg-1-chunk-16-left-64.int8.onnx') for k in ('encoder','decoder','joiner')}
    return sherpa_onnx.OnlineRecognizer.from_transducer(
        tokens=str(folder/'tokens.txt'),**parts,num_threads=2,sample_rate=16000,feature_dim=80,
        enable_endpoint_detection=False,decoding_method='greedy_search',provider='cpu')


def transcribe(model,pcm):
    stream=model.create_stream()
    t=time.monotonic()
    partials=[]
    last=''
    for i in range(0,len(pcm),1600):
        stream.accept_waveform(16000,pcm[i:i+1600])
        while model.is_ready(stream):
            model.decode_stream(stream)
        text=model.get_result(stream).strip().lower()
        if text!=last:
            partials.append([min(i+1600,len(pcm))/16000,time.monotonic()-t,text])
            last=text
    stream.accept_waveform(16000,np.zeros(12800,dtype=np.float32))
    stream.input_finished()
    while model.is_ready(stream):
        model.decode_stream(stream)
    return dict(partials=partials,actual=model.get_result(stream).strip().lower(),seconds=time.monotonic()-t)


def probe(folder):
    model=recognizer()
    results=[]
    for item in json.loads((folder/'manifest.json').read_text()):
        path=folder/item['file']
        assert hashlib.sha256(path.read_bytes()).hexdigest()==item['sha256']
        with wave.open(str(path),'rb') as f:
            assert (f.getnchannels(),f.getframerate(),f.getsampwidth())==(1,16000,2)
            pcm=np.frombuffer(f.readframes(f.getnframes()),dtype='<i2').astype(np.float32)/32768
        result=transcribe(model,pcm)
        reference=' '.join(item['transcript'])
        def words(s):
            return re.findall('[a-z0-9]+',s.lower())
        result.update(kind=item['kind'],file=item['file'],reference=reference,
                      exact=words(reference)==words(result['actual']),stop_detected='stop' in words(result['actual']))
        results.append(result)
    scores={k:sum(t['exact'] for t in results if t['kind']==k) for k in ('command','paced','stop','silence')}
    scores['stop_detected']=sum(t['stop_detected'] for t in results if t['kind']=='stop')
    out=folder/('sherpa-'+uuid.uuid4().hex[:10]+'.json')
    out.write_text(json.dumps(dict(scores=scores,trials=results),indent=2)+'\n')
    print(out,scores)
    if scores['stop_detected']!=5 or scores['silence']!=1:
        raise SystemExit('Stop or silence checks failed')


if __name__=='__main__':
    probe(Path(sys.argv[1]))
