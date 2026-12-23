"""One local CPU recognizer. Binary PCM enters via stdin and never goes to disk."""
from itertools import combinations
import hashlib
import json
from pathlib import Path
import re
import struct
import sys

import numpy as np
from tools.nitro_stream_probe import recognizer
from text_to_num import alpha2digit
from tools.early import EarlyTranscriber
from tools.final_speech import pool, transcribe


def normalize(text):
    text=text.lower().replace('one and a half','1.5').replace('one and one half','1.5').replace('1 and a half','1.5')
    text=re.sub(r'(?<=\d)["″]', ' in',text)
    text=re.sub(r'centered at (\d{3,}) (?=mm|cm|millimet|centimet)',r'centered at [check coordinates] \1 ',text)
    # Only separate a triple when there is exactly one full numeric parse.
    match=re.fullmatch(r'(.*?centered at )([a-z ]+) (millimeters?|centimeters?|meters?|inches)',text)
    if match:
        prefix,coords,unit=match.groups()
        tokens=coords.split()
        choices=set()
        if len(tokens)<=18:
            for i,j in combinations(range(1,len(tokens)),2):
                values=tuple(alpha2digit(' '.join(part),'en',threshold=0) for part in (tokens[:i],tokens[i:j],tokens[j:]))
                if all(re.fullmatch(r'(?:0|[1-9]\d*)(?:\.\d+)?',v) for v in values):
                    choices.add(values)
        if len(choices)==1:
            text=prefix+'('+', '.join(choices.pop())+') '+unit
        else:
            return normalize(prefix.strip())+' [check coordinates] '+coords+' '+unit
    text=alpha2digit(text,'en',threshold=0)
    for pattern,unit in [('millimet(?:er|re)s?','mm'),('centimet(?:er|re)s?','cm'),('met(?:er|re)s?','m'),('inch(?:es)?','in')]:
        text=re.sub(r'\b'+pattern+r'\b',unit,text)
    return text


class Session:
    def __init__(self,model):
        self.model=model
        self.stream=model.create_stream()
        self.closed=False
        self.quiet=0
        self.heard=False
        self.samples=0
        self.audio=bytearray()
        self.early=EarlyTranscriber(lambda pcm:pool.submit(transcribe,pcm),16000,pause_ms=400)

    def result(self):
        while self.model.is_ready(self.stream):
            self.model.decode_stream(self.stream)
        text=self.model.get_result(self.stream).strip().lower() if self.heard else ''
        return dict(raw=text,text=normalize(text),final=self.closed,stop=bool(re.search(r'\bstop\b',text)),samples=self.samples)

    def feed(self,pcm):
        if self.closed or not 0<len(pcm)<=8000 or not np.isfinite(pcm).all():
            raise ValueError('invalid audio frame')
        self.samples+=len(pcm)
        data=np.rint(np.clip(pcm,-1,1)*32767).astype('<i2').tobytes()
        self.audio.extend(data)
        self.early.feed(data,self.audio)
        if self.early._heard and self.early._silent< len(pcm):
            self.heard=True
            self.quiet=0
        else:
            self.quiet+=len(pcm)
        self.stream.accept_waveform(16000,pcm)
        if self.samples>=16000*60 or (self.heard and self.quiet>=24000):
            return self.finish()
        return self.result()

    def finish(self):
        if self.closed:
            raise ValueError('closed')
        self.closed=True
        self.stream.accept_waveform(16000,np.zeros(12800,dtype=np.float32))
        self.stream.input_finished()
        result=self.result()
        result['engine']='stream'
        if self.heard and not result['stop']:
            try:
                text=self.early.take() or pool.submit(transcribe,bytes(self.audio)).result(timeout=7)
                if text and text.lower().strip(' .!?') not in ('you','thank you','thanks for watching'):
                    final=normalize(text)
                    if '[check coordinates]' in final:
                        # Only restore separators when BOTH recognizers agree on every digit.
                        triple=re.search(r'centered at (\([0-9., ]+\)) (mm|cm)',result['text'])
                        merged=re.search(r'centered at \[check coordinates\] (\d+) (mm|cm)',final)
                        if triple and merged and triple[2]==merged[2] and re.sub('[, ]','',''.join(triple[1][1:-1]))==merged[1]:
                            final=final.replace('[check coordinates] '+merged[1],triple[1])
                    result.update(raw=text,text=final,engine='whisper',
                                  stop=bool(re.search(r'\bstop\b',text.lower())))
            except Exception:
                result['fallback']=True
        self.audio.clear()
        return result


def serve():
    for line in Path('gates/speech-model.sha256').read_text().splitlines():
        digest,name=line.split()
        with open(name,'rb') as f:
            if hashlib.file_digest(f,'sha256').hexdigest()!=digest:
                raise ValueError('speech model digest')
    model=recognizer()
    source=sys.stdin.buffer
    session=None
    while header:=source.read(4):
        size,=struct.unpack('<I',header)
        if size==1:
            session=Session(model)
            result=session.result()
        elif session is None or size>16000 or size%2:
            raise ValueError('speech protocol')
        elif size==0:
            result=session.finish()
        else:
            data=source.read(size)
            if len(data)!=size:
                raise ValueError('short frame')
            result=session.feed(np.frombuffer(data,dtype='<i2').astype(np.float32)/32768)
        print(json.dumps(result),flush=True)


if __name__=='__main__':
    serve()
