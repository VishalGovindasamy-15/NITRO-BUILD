"""Local-only Sculta integration checks and real process/library measurements."""
import json
import math
import platform
import resource
import statistics
import subprocess
import time
from tools import gate


def command(args, timeout=900):
    result = gate.run_command(args, gate.ROOT, timeout)
    if result['exit_code']:
        raise gate.GateError(json.dumps(result))
    return result


def provenance():
    upstream = gate.ROOT / '.cache/sculta'
    entry = gate.read_json(gate.ROOT / 'gates/upstreams.lock.json')['upstreams'][0]
    head = command(['git', '--git-dir=' + str(upstream / '.git'), '--work-tree=' + str(upstream), 'rev-parse', 'HEAD'])['stdout'].strip()
    if head != entry['commit']:
        raise gate.GateError('Sculta revision mismatch')
    for path, digest in entry['files'].items():
        if gate.file_hash(upstream / path) != digest:
            raise gate.GateError('Sculta pinned input changed: ' + path)
    patch = command(['git', '--git-dir=' + str(upstream / '.git'), '--work-tree=' + str(upstream), 'diff'])['stdout']
    if patch != (gate.ROOT / 'patches/sculta/0001-update-dae-regression.patch').read_text():
        raise gate.GateError('Unexpected Sculta modifications')
    extra = command(['git', '--git-dir=' + str(upstream / '.git'), '--work-tree=' + str(upstream), 'ls-files', '--others', '--exclude-standard'])['stdout']
    if extra.strip():
        raise gate.GateError('Unregistered upstream source files')
    return {'revision':head,'patch_sha256':gate.file_hash(gate.ROOT / 'patches/sculta/0001-update-dae-regression.patch'),
            'distribution':'LOCAL ONLY: user deferred licensing decision', 'license':entry['license']}


def build():
    provenance()
    return command(['cargo','build','-p','nitro-geometry','--release','--locked','--offline'])


def lint():
    paths = sorted(str(p) for p in (gate.ROOT / 'crates/geometry').rglob('*.rs'))
    formatting = command(['rustfmt','--edition','2021','--check',*paths])
    clippy = command(['cargo','clippy','-p','nitro-geometry','--all-targets','--locked','--offline','--','-D','warnings'])
    return {'format':formatting,'clippy':clippy}


def smoke():
    p = subprocess.run([str(gate.ROOT / 'target/release/geometry_probe'),'1'],
                       input=(gate.ROOT / 'fixtures/geometry/hole.pipe').read_text(),text=True,capture_output=True,timeout=30)
    if p.returncode:
        raise gate.GateError(p.stderr)
    result=json.loads(p.stdout)
    inv=result['result']['inspection']
    if not inv['watertight'] or inv['genus'] != 1:
        raise gate.GateError('Real hole smoke failed')
    return result


def benchmark():
    binary=gate.ROOT / 'target/release/geometry_probe'
    results={}; metrics=[]
    for name in ('block','hole'):
        script=(gate.ROOT / f'fixtures/geometry/{name}.pipe').read_text()
        cold=[]; samples=[]
        for _ in range(20):
            start=time.perf_counter()
            p=subprocess.run([str(binary),'1'],input=script,text=True,capture_output=True,check=True,timeout=30)
            cold.append((time.perf_counter()-start)*1000); samples.append(json.loads(p.stdout))
        rss_path = gate.ROOT / '.build' / ('probe-rss-' + name + '.txt')
        p=subprocess.run(['/usr/bin/time','-f','%M','-o',str(rss_path),str(binary),'100'],input=script,text=True,capture_output=True,check=True,timeout=30)
        isolated_rss = int(rss_path.read_text().strip())
        warm=json.loads(p.stdout); samples.append(warm)
        for sample in samples:
            inv=sample['result']['inspection']
            if not inv['watertight'] or inv['nan_verts'] or inv['degenerate_faces'] or max(abs(a-b) for a,b in zip(inv['size'],[100,50,20])) >= 1:
                raise gate.GateError('Benchmark mesh or bounds invalid')
        def summary(values):
            if not values or any(not math.isfinite(v) or v < 0 for v in values):
                raise gate.GateError('Invalid timing samples')
            return {'p50_ms':statistics.median(values),'p95_ms':sorted(values)[math.ceil(.95*len(values))-1]}
        results[name]={'cold_process':summary(cold),'warm_library':summary(warm['evaluation_ms']),
                       'cold_samples_ms':cold,'warm_samples_ms':warm['evaluation_ms'],
                       'peak_rss_kib':isolated_rss,'output_bytes':len(p.stdout.encode()),'inspection':warm['result']['inspection']}
        value = results[name]['warm_library']['p95_ms']
        if max(warm['evaluation_ms']) >= 100:
            raise gate.GateError('Simple geometry must be below 100 ms')
        metrics.append(dict(gate.metric(name+'_warm_geometry_p95',value,'ms',100,'<='),quantile='p95'))
        metrics.append(gate.metric(name+'_isolated_peak_rss',isolated_rss,'KiB'))
    metrics.append(gate.metric('geometry_probe_peak_child_rss',resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss,'KiB'))
    scaling = json.loads(command([str(gate.ROOT / 'target/release/transaction_probe')])['stdout'])
    return {'fixtures':results,'metrics':metrics,'device':platform.platform(),
            'cold_definition':'Fresh process; OS cache not purged. Warm library repeats within a process.',
            'rss_definition':'Child high-water RSS of this process; includes prior build children; not isolated probe RSS.',
            'transaction_scaling':scaling,'invalid_meshes':0,'vram':'not used','model_size':'no language model at M01'}
