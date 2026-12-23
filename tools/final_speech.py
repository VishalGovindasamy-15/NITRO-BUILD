"""Run local whisper.cpp with an anonymous in-memory WAV. No recording files."""
import os
import re
import subprocess
import wave
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

pool=ThreadPoolExecutor(max_workers=1)


def transcribe(pcm):
    model=Path('.cache/ggml-base.en.bin')
    with os.fdopen(os.memfd_create('speech'),'w+b') as f:
        with wave.open(f,'wb') as wav:
            wav.setparams((1,2,16000,0,'NONE',''))
            wav.writeframes(pcm)
        f.seek(0)
        result=subprocess.run(['.build/whisper/bin/whisper-cli','-ng','-nt','-np','-t','4',
            '-m',str(model),'-f',f'/proc/self/fd/{f.fileno()}'],pass_fds=(f.fileno(),),
            capture_output=True,text=True,timeout=6,check=True)
    return re.sub(r'\[.*?\]','',result.stdout).strip()
