"""Measure pause-triggered Whisper decoding on generated speech only."""
from tools.speech_report import words, measures, distance
import json, hashlib, subprocess, tempfile, wave, uuid, time, sys
from pathlib import Path
import numpy as np


def split(pcm):
    start=None
    last=0
    for i in range(0,len(pcm),320):
        frame=pcm[i:i+320]
        energy=np.sqrt(np.mean(frame.astype(float)**2))/32768
        if energy>0.006:
            if start is None:
                start=max(0,i-3200)
            last=i+len(frame)
        if start is not None and i-last>=7200:
            yield start,i
            start=None
    if start is not None:
        yield start,len(pcm)


def recognize(pcm):
    with tempfile.TemporaryDirectory() as tmp:
        path=Path(tmp)/'utterance.wav'
        with wave.open(str(path),'wb') as f:
            f.setparams((1,2,16000,0,'NONE','not compressed'))
            f.writeframes(pcm.tobytes())
        start=time.perf_counter()
        res=subprocess.run(['.build/whisper/bin/whisper-cli','-m','.cache/ggml-tiny.en.bin','-np','-nt','-ng','-t','2','-f',str(path)],check=True,text=True,capture_output=True,timeout=60)
        return {'text':res.stdout.strip(),'decode_seconds':time.perf_counter()-start}


def run(folder):
    rows=[]
    for item in json.loads((folder/'manifest.json').read_text()):
        path=folder/item['file']
        assert item['source']=='synthetic' and hashlib.sha256(path.read_bytes()).hexdigest()==item['sha256']
        with wave.open(str(path),'rb') as f:
            pcm=np.frombuffer(f.readframes(f.getnframes()),dtype='<i2')
        chunks=[dict(start_s=a/16000,end_s=b/16000,**recognize(pcm[a:b])) for a,b in split(pcm)]
        text=' '.join(c['text'] for c in chunks)
        ref=' '.join(item['transcript'])
        rows.append(dict(kind=item['kind'],file=item['file'],segments=chunks,reference=ref,actual=text,expected=measures(ref),reported=measures(text),word_errors=distance(words(text),words(ref)),length=len(words(ref))))
    commands=[r for r in rows if r['kind']=='command']
    scores=dict(wer=sum(r['word_errors'] for r in commands)/sum(r['length'] for r in commands),
                measures=sum(r['reported']==r['expected'] for r in commands if r['expected']),
                stops=sum('stop' in words(r['actual']) for r in rows if r['kind']=='stop'),
                false_stops=sum('stop' in words(r['actual']) for r in rows if r['kind']!='stop'),
                silence_clear=all(not r['actual'] for r in rows if r['kind']=='silence'))
    out=folder/('pause-'+uuid.uuid4().hex[:10]+'.json')
    out.write_text(json.dumps(dict(scores=scores,trials=rows),indent=2)+'\n')
    print(out,scores,flush=True)


if __name__=="__main__":
    for root in sys.argv[1:]:
        run(Path(root))
