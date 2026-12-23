"""Verify upstream artifact then adjust only NeMo's buffered window metadata."""
from pathlib import Path
import hashlib
import tarfile
import onnx

ARCHIVE=Path('.cache/parakeet.tar.bz2')
SHA='dead05a9149f6f02d373f3eb4553c74af4f189ff74889b5e210b35ca102655da'
NAME='sherpa-onnx-nemo-parakeet-unified-en-0.6b-int8-streaming-240ms'
OUT=Path('.cache/parakeet')
def prepare():
    with ARCHIVE.open('rb') as stream:
        if hashlib.file_digest(stream,'sha256').hexdigest()!=SHA:
            raise ValueError('Incorrect Parakeet archive')
    OUT.mkdir(exist_ok=True)
    with tarfile.open(ARCHIVE) as archive:
        archive.extractall('.cache',filter='data')
    root=Path('.cache')/NAME
    for name in ('tokens.txt','decoder.int8.onnx','joiner.int8.onnx'):
        (OUT/name).write_bytes((root/name).read_bytes())
    model=onnx.load(root/'encoder.int8.onnx')
    # Dynamic encoder accepts variable length input. 640 ms hop, 160 ms lookahead.
    settings={'left_encoder_frames':'30','left_feature_frames':'240','chunk_feature_frames':'64',
              'chunk_encoder_frames':'8','latency':'800ms','comment':'Local CPU buffered streaming'}
    for prop in model.metadata_props:
        if prop.key in settings:
            prop.value=settings.pop(prop.key)
    if settings:
        raise ValueError('Wrong streaming model')
    onnx.save(model,OUT/'encoder.int8.onnx')

if __name__=='__main__':
    prepare()
