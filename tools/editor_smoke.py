"""Launch a real release host and browser; always stop the host on exit."""
import json
import os
from pathlib import Path
import re
import subprocess
import time
import urllib.request
import uuid
from tools import gate


def run(model=False,wav=None,examples=False,design=False,spoken=False):
    stop=bool(wav and str(wav).endswith("-stop.wav"))
    base=Path(os.environ.get('NITRO_EVIDENCE_DIR',str(gate.ROOT/'reports/M05A')))
    directory=base.resolve()/('browser-'+uuid.uuid4().hex[:10]);directory.mkdir(parents=True)
    env=dict(os.environ,NITRO_PORT='0',NITRO_WEB_DIR=str(gate.ROOT/'web/dist'))
    with (directory/'host.log').open('w') as log:
        metadata=None
        host=subprocess.Popen([str(gate.ROOT/'target/release/nitro-host')],cwd=gate.ROOT,env=env,stdout=log,stderr=subprocess.STDOUT)
        try:
            address=None
            for _ in range(200):
                text=(directory/'host.log').read_text()
                match=re.search(r'http://127\.0\.0\.1:\d+',text)
                if match:address=match[0];break
                if host.poll() is not None:raise gate.GateError(text)
                time.sleep(.05)
            if not address:raise gate.GateError('Host startup timed out')
            with urllib.request.urlopen(address+'/health',timeout=5) as response:health=json.load(response)
            (directory/'health.json').write_text(json.dumps(health)+'\n')
            status=Path(f'/proc/{host.pid}/status').read_text()
            rss=int(re.search(r'^VmRSS:\s+(\d+)',status,re.M)[1]);(directory/'host-resource.json').write_text(json.dumps({'idle_rss_kib':rss})+'\n')
            browser_env=dict(os.environ,NITRO_TEST_URL=address,NITRO_REPORT_DIR=str(directory))
            if wav:browser_env["NITRO_WAV"]=str(Path(wav).resolve())
            result=subprocess.run(['npm','test','--','spoken-design.spec.ts' if spoken else '/design[.]spec[.]ts$' if design else 'examples.spec.ts' if examples else 'stop.spec.ts' if stop else 'speech.spec.ts' if wav else 'model.spec.ts' if model else 'editor.spec.ts'],cwd=gate.ROOT/'web',env=browser_env,text=True,capture_output=True,timeout=240)
            (directory/'browser.log').write_text(result.stdout+result.stderr)
            if result.returncode:raise gate.GateError(f'Browser acceptance failed: {directory}')
            report=json.loads((directory/'browser-results.json').read_text())
            stats=report['stats']
            if stats['unexpected'] or stats['skipped'] or stats['flaky'] or stats['expected']!=(1 if design or spoken else 2 if examples else 1 if stop else 3 if wav else 1 if model else 4):
                raise gate.GateError('Browser registry or pass-only contract failed')
            metadata={'directory':str(directory),'browser_stats':stats,'idle_rss_kib':rss,'health':health}
            return metadata
        finally:
            host.terminate()
            try:host.wait(timeout=10)
            except subprocess.TimeoutExpired:host.kill();host.wait(timeout=10)
            if metadata is not None:metadata['host_exit_code']=host.returncode


if __name__=='__main__':
    print(json.dumps(run(),indent=2))
