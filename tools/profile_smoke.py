"""Test account selection and logout with disposable folders. No Google or real accounts."""
from pathlib import Path
import json
import os
import shutil
import subprocess
import tempfile
from urllib import request,error

def run():
    root=Path(__file__).resolve().parents[1]
    with tempfile.TemporaryDirectory() as tmp:
        folder=Path(tmp)
        (folder/'tools').mkdir()
        shutil.copyfile(root/'tools/gemini_plan.py',folder/'tools/gemini_plan.py')
        for attempt in range(2):
            with subprocess.Popen([root/'target/release/nitro-host'],env=dict(os.environ,NITRO_PORT='0'),cwd=folder,stdout=subprocess.PIPE,text=True) as host:
                try:
                    base=host.stdout.readline().strip().split()[-1]
                    assert base.startswith('http://127.0.0.1:')
                    def call(action,profile='default',label='',path='providers',**extra):
                        data={'provider':'antigravity','account':profile,**extra}
                        if path=='providers':
                            data.update(action=action,label=label)
                        req=request.Request(base+'/api/'+path,json.dumps(data).encode(),headers={'Content-Type':'application/json'})
                        with request.urlopen(req,timeout=10) as result:
                            return json.load(result)
                    def refused(*args,**kw):
                        try:
                            call(*args,**kw)
                        except error.HTTPError as exc:
                            assert exc.code==400
                            return
                        raise AssertionError('Expected a rejected request')
                    if not attempt:
                        p=call('add',label='Studio')['profiles']['current']
                        assert p!='default'
                        refused('switch','../invalid')
                        refused('logout','default')
                        refused('add',p,'Studio')
                        assert call('rename',p,'Workshop')['profiles']['names'][p]=='Workshop'
                        for suffix in ['', '-'+p]:
                            path=folder/'.build'/('gemini-plan'+suffix)/'google/antigravity-acp/antigravity-oauth-token'
                            path.parent.mkdir(parents=True)
                            path.write_text('fixture')
                        call('logout',p)
                        assert not path.exists()
                        assert (folder/'.build/gemini-plan/google/antigravity-acp/antigravity-oauth-token').read_text()=='fixture'
                    else:
                        status=call('status')
                        assert status['profiles']['current']==p
                        assert status['profiles']['names'][p]=='Workshop'
                        assert not status['antigravity']
                        assert call('switch')['profiles']['current']=='default'
                        refused('login',p)
                        refused('','default',path='model',request='create a box',model='gemini',base_rev=0,consent=True)
                finally:
                    host.terminate()
                    host.wait(timeout=5)
        print('Isolated profile persistence, switch, rename, stale-request rejection and logout passed')
if __name__=='__main__':
    run()
