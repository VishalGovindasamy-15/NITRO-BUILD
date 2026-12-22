"""Semantic-scene product stages. Real replay traces remain in sealed evidence."""
import json
from tools import gate, m01


def build():
    return m01.command(['cargo','build','-p','nitro-domain','--release','--locked','--offline'])


def lint():
    paths=sorted(str(p) for p in (gate.ROOT/'crates/domain').rglob('*.rs'))
    return {'format':m01.command(['rustfmt','--edition','2021','--check',*paths]),
            'clippy':m01.command(['cargo','clippy','-p','nitro-domain','--all-targets','--locked','--offline','--','-D','warnings'])}


def smoke():
    result=m01.command([str(gate.ROOT/'target/release/scene_probe'),'fixture'])
    actual=json.loads(result['stdout'])
    expected=gate.read_json(gate.ROOT/'fixtures/scene/table-v1.json')
    if actual!=expected:
        raise gate.GateError('Golden scene differs from real fixture generator')
    return actual


def benchmark():
    result=m01.command([str(gate.ROOT/'target/release/scene_probe')])
    trace=json.loads(result['stdout'])
    if trace['objects']!=50 or len(trace['traces'])!=100:
        raise gate.GateError('Incomplete scene replay')
    for n,item in enumerate(trace['traces']):
        if item['changed']!=[f'extra{n%45:02}'] or item['rebuilt']:
            raise gate.GateError('Unrelated scene invalidation')
    values=sorted(trace['samples_ms'])
    if len(values)!=100 or values[94]>=200:
        raise gate.GateError('Scene edit p95 budget exceeded')
    return {'metrics':[gate.metric('scene_edit_p95',values[94],'ms',200,'<=')], 'replay':trace}
