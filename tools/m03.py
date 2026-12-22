"""Streaming protocol product stages."""
import json
import subprocess
from tools import gate, m01


def build():
    return m01.command(['cargo','build','-p','nitro-protocol','--release','--locked','--offline'])


def lint():
    paths=sorted(str(p) for p in (gate.ROOT/'crates/protocol').rglob('*.rs'))
    return {'format':m01.command(['rustfmt','--edition','2021','--check',*paths]),
            'clippy':m01.command(['cargo','clippy','-p','nitro-protocol','--all-targets','--locked','--offline','--','-D','warnings'])}


def smoke():
    corpus=(gate.ROOT/'fixtures/protocol/operations.ndjson').read_bytes()
    p=subprocess.run([str(gate.ROOT/'target/release/protocol_probe')],input=corpus,capture_output=True,timeout=30,check=True)
    records=json.loads(p.stdout)
    if [r['op_id'] for r in records]!=['a','b','c']:
        raise gate.GateError('Protocol smoke lost or reordered records')
    return {'records':records,'output_bytes':len(p.stdout)}


def benchmark():
    result=json.loads(m01.command([str(gate.ROOT/'target/release/protocol_probe'),'benchmark'])['stdout'])
    if result['accepted']!=3000 or len(result['samples_ms'])!=1000:
        raise gate.GateError('Incomplete streaming benchmark')
    values=sorted(result['samples_ms'])
    return {'metrics':[dict(gate.metric('three_streamed_records_p95',values[949],'ms'),quantile='p95')], 'samples':result}
