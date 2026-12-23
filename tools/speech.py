"""One local CPU recognizer. Binary PCM enters via stdin and never goes to disk."""
from itertools import combinations
import hashlib
import json
from pathlib import Path
import re
import struct
import sys

import numpy as np
import sherpa_onnx
from text_to_num import alpha2digit
from tools.early import EarlyTranscriber
from concurrent.futures import Future


def recognizer():
    folder=Path('.cache/parakeet')
    return sherpa_onnx.OnlineRecognizer.from_transducer(
        tokens=str(folder/'tokens.txt'),num_threads=4,feature_dim=128,
        **{k:str(folder/f'{k}.int8.onnx') for k in ('encoder','decoder','joiner')},
        enable_endpoint_detection=False,decoding_method='greedy_search',provider='cpu')



def normalize(text):
    text=text.lower().replace('one and a half','1.5').replace('one and one half','1.5').replace('1 and a half','1.5')
    text=re.sub(r'(?<=\d)["″]', ' in',text)
    text=re.sub(r'(?<=\d)\s*[×x]\s*(?=\d)',' by ',text)
    text=re.sub(r'(?<=\d)(mm|cm|m|in)\b',r' \1',text)
    text=re.sub(r'centered at (?=\d+(?: \d+)? (?:mm|cm|m|in)\b)','centered at [check coordinates] ',text)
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
    # Separate a fused first measurement only when the other two sizes and unit follow it.
    text=re.sub(r'\b((?:called|named) [a-z_]+)(\d+(?:\.\d+)?)(?= by \d+(?:\.\d+)? by \d+(?:\.\d+)? (?:mm|cm|m|in|millimeters?|centimeters?|meters?|inches)\b)',r'\1 \2',text)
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

        self.early=EarlyTranscriber(self.snapshot,16000,pause_ms=400)

    def snapshot(self,_):
        # Freeze only text on a short pause. Freefall invalidates it on resumed speech.
        task=Future()
        task.set_result(self.model.get_result(self.stream))
        return task

    def result(self):
        while self.model.is_ready(self.stream):
            self.model.decode_stream(self.stream)
        text=self.model.get_result(self.stream).strip().lower() if self.heard else ''
        return dict(raw=text,engine="parakeet-unified-en-0.6b",text=normalize(text),final=self.closed,stop=bool(re.search(r'\bstop\b',text)),samples=self.samples)

    def feed(self,pcm):
        if self.closed or not 0<len(pcm)<=8000 or not np.isfinite(pcm).all():
            raise ValueError('invalid audio frame')
        self.samples+=len(pcm)
        data=np.rint(np.clip(pcm,-1,1)*32767).astype('<i2').tobytes()
        self.early.feed(data,b"")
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
        self.early.take()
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
