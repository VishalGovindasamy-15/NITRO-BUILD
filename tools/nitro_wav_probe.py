"""Independent offline PocketSphinx smoke baseline for synthetic WAVs."""
from pathlib import Path
import hashlib
import json
import re
import subprocess
import sys
import time
import uuid


def test(folder,engine):
    data=json.loads((folder/'manifest.json').read_text())
    results=[]
    for item in data:
        path=folder/item['file']
        assert hashlib.sha256(path.read_bytes()).hexdigest()==item['sha256']
        start=time.monotonic()
        command=['ffmpeg','-nostdin','-loglevel','error','-i',str(path),'-af',
                 'apad=pad_dur=1,asr,ametadata=mode=print:key=lavfi.asr.text:file=-','-f','null','-']
        if engine=='whisper':
            command=['.build/whisper/bin/whisper-cli','-m','.cache/ggml-tiny.en.bin','-np','-nt','-ng','-t','3','-f',str(path)]
        raw=subprocess.check_output(command,text=True,timeout=60)
        actual=raw.strip() if engine=='whisper' else ' '.join(line.split('=',1)[1] for line in raw.splitlines() if line.startswith('lavfi.asr.text='))
        reference=' '.join(item['transcript'])
        def words(text):
            return re.findall(r'[a-z0-9]+',text.lower())
        results.append(dict(file=item['file'],kind=item['kind'],seconds=time.monotonic()-start,
                            reference=reference,actual=actual,exact=words(reference)==words(actual),
                            stop_detected='stop' in words(actual)))
    scores={kind:sum(t['exact'] for t in results if t['kind']==kind) for kind in ['command','paced','stop','silence']}
    scores['stop_detected']=sum(t['stop_detected'] for t in results if t['kind']=='stop')
    out=folder/(engine+'-'+uuid.uuid4().hex[:10]+'.json')
    out.write_text(json.dumps(dict(scores=scores,trials=results),indent=2)+'\n')
    print(out,scores)
    if scores['stop_detected']!=5 or scores['silence']!=1:
        raise SystemExit('Stop or silence checks failed')


if __name__=='__main__':
    test(Path(sys.argv[1]),sys.argv[2])
