"""Build local synthetic fixtures only. No microphone or network."""
import hashlib
import json
from pathlib import Path
import re
import sys
import subprocess
import tempfile
import wave
from uuid import uuid4

import numpy as np
from scipy.signal import resample_poly

RATE=16000
VOICES=('en-us','en-gb','en-gb-scotland')


def spoken(text):
    for token,word in [('mm','millimeters'),('cm','centimeters'),('m','meters')]:
        text=re.sub(r'\b'+token+r'\b',word,text)
    return text.replace('(', ' ').replace(')', ' ').strip()


def synth(text,voice,speed):
    if voice=='piper-lessac':
        from piper_tts import PiperVoice, SynthesisConfig
        if not hasattr(synth,'engine'):
            synth.engine=PiperVoice.load('.cache/vits-piper-en_US-lessac-medium/en_US-lessac-medium.onnx')
        config=SynthesisConfig(length_scale=155/speed)
        samples=np.concatenate([c.audio_float_array for c in synth.engine.synthesize(spoken(text),syn_config=config)])
        return resample_poly(samples,RATE,synth.engine.config.sample_rate)
    with tempfile.TemporaryDirectory() as folder:
        path=Path(folder)/'part.wav'
        subprocess.run(['espeak-ng','-v',voice,'-s',str(speed),'-w',str(path),'--',spoken(text)],check=True)
        with wave.open(str(path),'rb') as f:
            assert f.getnchannels()==1 and f.getsampwidth()==2
            y=np.frombuffer(f.readframes(f.getnframes()),dtype='<i2').astype(float)
            samples=resample_poly(y,RATE,f.getframerate())
            assert np.max(np.abs(samples))>100
            return samples


def generate(out):
    out.mkdir(parents=True,exist_ok=False)
    records=[]
    def write(kind,segments,labels,pace=155):
        index=len(records)
        voice=VOICES[index%3]
        pieces=[np.zeros(RATE//4)]
        for segment in segments:
            pieces.extend([synth(segment,voice,pace),np.zeros(RATE//2)])
        samples=np.concatenate(pieces)
        if segments:
            samples*=26000/np.max(np.abs(samples))
        path=out/f'{index:02d}-{kind}.wav'
        with wave.open(str(path),'wb') as f:
            f.setparams((1,2,RATE,0,'NONE','not compressed'))
            f.writeframes(np.rint(samples).astype('<i2').tobytes())
        with wave.open(str(path),'rb') as f:
            assert (f.getnchannels(),f.getsampwidth(),f.getframerate())==(1,2,RATE)
            data=np.frombuffer(f.readframes(f.getnframes()),dtype='<i2')
            assert len(data)==len(samples)
            assert bool(np.any(data))==bool(segments)
        records.append(dict(file=path.name,kind=kind,source='synthetic',voice=voice,speed=pace,
                            transcript=[spoken(s) for s in segments],labels=labels,
                            seconds=len(samples)/RATE,sha256=hashlib.sha256(path.read_bytes()).hexdigest()))
    cases=json.loads(Path('fixtures/model/frozen.json').read_text())
    for group in ['creates','relative','units','assemblies','corrections']:
        for index,(prompt,initial,expected) in enumerate(cases[group]):
            write('command',[prompt],dict(case=f'{group}-{index}',initial=initial,expected=expected))
    for i in range(10):
        height=150+i*10
        write('paced',[f'Create a box called base 200 by 120 by 20 millimeters.',
                       f'Add a cylinder called post with diameter 30 millimeters and height {height} millimeters.',
                       f'Move post along positive Z by {height//2+10} millimeters.'],
               dict(expected=[['base','box',200,120,20],['post','cylinder',30,30,height,0,0,height//2+10]]),125+i*4)
    for i in range(5):
        write('stop',['Stop.'],dict(action='stop'),115+25*i)
    write('silence',[],dict(action='none'))
    assert len(records)==46 and len(set(r['sha256'] for r in records))==46
    (out/'manifest.json').write_text(json.dumps(records,indent=2)+'\n')
    print(out,len(records),round(sum(r['seconds'] for r in records),2))


if __name__=='__main__':
    if "--piper" in sys.argv: VOICES=("piper-lessac",)*3
    generate(Path('reports/audio-fixtures')/uuid4().hex[:10])
