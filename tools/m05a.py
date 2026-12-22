"""Release editor stages and independently measured distribution budgets."""
import gzip
import json
import os
from pathlib import Path
import subprocess
from tools import gate, m01


def build():
    install=m01.command(['npm','ci','--prefix','web','--ignore-scripts','--offline'])
    web=m01.command(['npm','run','--prefix','web','build'])
    host=m01.command(['cargo','build','-p','nitro-host','--release','--locked','--offline'])
    return {'dependency_restore':install,'web':web,'host':host}


def lint():
    paths=sorted(str(p) for p in (gate.ROOT/'crates/host').rglob('*.rs'))
    check=m01.command(['npm','run','--prefix','web','check'])
    if '0 errors and 0 warnings' not in check['stdout']:
        raise gate.GateError('Editor must have zero type-check errors and warnings')
    return {'web':check,'format':m01.command(['rustfmt','--edition','2021','--check',*paths]),
            'clippy':m01.command(['cargo','clippy','-p','nitro-host','--all-targets','--locked','--offline','--','-D','warnings'])}


def smoke():
    # In-memory host transactions use the real kernel; HTTP/browser smoke is a
    # mandatory acceptance test with its own live process and full teardown.
    result=m01.command(['cargo','test','-p','nitro-host','--test','editor','--locked','--offline'])
    if '3 passed; 0 failed; 0 ignored' not in result['stdout']:
        raise gate.GateError('Host transaction registry mismatch')
    return result


def benchmark(evidence=None):
    server=(gate.ROOT/'target/release/nitro-host').stat().st_size
    assets={p.relative_to(gate.ROOT/'web/dist').as_posix():{'bytes':p.stat().st_size,'gzip_bytes':len(gzip.compress(p.read_bytes(),mtime=0))}
            for p in (gate.ROOT/'web/dist').rglob('*') if p.is_file()}
    compressed=sum(a['gzip_bytes'] for a in assets.values())
    if not assets or server>=30_000_000 or compressed>=3_000_000:
        raise gate.GateError('Distribution budget failed')
    metrics=[gate.metric('stripped_host_bytes',server,'bytes',30_000_000,'<='),gate.metric('initial_web_gzip_bytes',compressed,'bytes',3_000_000,'<=')]
    result={'metrics':metrics,'assets':assets,'external_helpers':{'browser':'Development-only system Chrome; not shipped with server','model':'None loaded or shipped at M05A'}}
    if evidence:
        files=list(Path(evidence).rglob('frame-trace.json'))
        if len(files)!=1:raise gate.GateError('Exactly one fresh browser frame trace required')
        trace=gate.read_json(files[0]);rss=gate.read_json(files[0].parent/'host-resource.json')['idle_rss_kib']
        if len(trace['trace']['edits'])!=30 or trace['p95_ms']>=200 or rss*1024>=150_000_000:
            raise gate.GateError('Live editor latency or idle memory budget failed')
        metrics.extend([dict(gate.metric('edit_to_presented_frame_p95',trace['p95_ms'],'ms',200,'<='),quantile='p95'),gate.metric('idle_host_rss',rss*1024,'bytes',150_000_000,'<=')])
        result['browser_frame_trace']=trace
    return result


def launch():
    build()
    os.execv(str(gate.ROOT/'target/release/nitro-host'),['nitro-host'])
