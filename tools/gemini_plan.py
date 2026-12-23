"""Isolated Google CLI adapter. Communicates only through JSON lines with the host."""
import hashlib
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import threading
import time
from urllib.parse import urlsplit

ROOT=Path(__file__).resolve().parents[1]
CLI=ROOT/'.cache/agy/antigravity'
DIGEST='d44ab3fb5911bb0d5cf11ec64b53c6bb5f53d2958b01431c99ab3c3750052fab'
def account_path(profile,root=ROOT/'.build'):
    if profile=='default':
        folder=root/'gemini-plan'
    elif isinstance(profile,str) and len(profile)==32 and all(c in '0123456789abcdef' for c in profile):
        folder=root/('gemini-plan-'+profile)
    else:
        raise ValueError('Invalid profile')
    if folder.is_symlink():
        raise ValueError('Unexpected link')
    return folder

def logout(account):
    target=account/'google'/'antigravity-acp'
    if target.is_symlink() or target.parent.is_symlink():
        raise ValueError('Unexpected link')
    for name in ('antigravity-oauth-token','antigravity-oauth-token-unified','antigravity-oauth-token-unified-session','acp_token.json'):
        (target/name).unlink(missing_ok=True)
    (account/'link').unlink(missing_ok=True)

ACCOUNT=account_path('default')
def command():
    return ['/usr/bin/bwrap','--die-with-parent','--new-session','--unshare-pid','--unshare-ipc',
            '--unshare-uts','--clearenv','--ro-bind','/usr','/usr','--symlink','usr/bin','/bin',
            '--symlink','usr/lib','/lib','--symlink','usr/lib64','/lib64','--proc','/proc','--dev','/dev',
            '--ro-bind','/etc/ssl/certs','/etc/ssl/certs','--ro-bind','/etc/resolv.conf','/etc/resolv.conf',
            '--ro-bind','/etc/hosts','/etc/hosts','--tmpfs','/tmp','--dir','/work','--chdir','/work',
            '--ro-bind',str(CLI),'/opt/antigravity','--ro-bind',str(ROOT/'tools/plan-browser.sh'),'/opt/xdg-open',
            '--bind',str(ACCOUNT),'/profile','--setenv','HOME','/profile','--setenv','PATH','/opt:/usr/bin',
            '--setenv','DISPLAY',os.environ.get('DISPLAY',''),'--setenv','BROWSER','/opt/xdg-open','--setenv','LANG','C.UTF-8',
            '/opt/antigravity','acp','--gemini-dir=/profile/google','--app-data-dir=antigravity-acp',
            '--disable-telemetry','--sandbox','--include-default-customizations=false']

def models(session):
    options=session.get('models',{}).get('availableModels',[])
    if not options:
        options=next((o.get('options',[]) for o in session.get('configOptions',[]) if o.get('category')=='model'),[])
    return [name for o in options if isinstance(name:=o.get('modelId',o.get('value')),str)
            and 'gemini' in (name+' '+o.get('name','')).lower()]

def approved_url(url):
    u=urlsplit(url)
    return (u.scheme=='https' and u.netloc=='accounts.google.com') or (u.scheme=='http' and u.hostname=='127.0.0.1' and u.username is None and u.port is not None and u.port>=1024 and u.path=='/onboarding')

def output(**data):
    print(json.dumps(data),flush=True)

def continue_login(url):
    # The CLI first opens its own onboarding page. A click there launches Google separately.
    if not approved_url(url) or urlsplit(url).scheme!='https':
        return
    edge=ROOT/'.cache/edge-dev/opt/microsoft/msedge-dev/msedge'
    cmd=[str(edge),'--user-data-dir='+str(ROOT/'.build/edge-profile')] if edge.is_file() else ['/usr/bin/xdg-open']
    subprocess.Popen([*cmd,url],stdin=subprocess.DEVNULL,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,start_new_session=True)

def watch():
    path=ACCOUNT/'link'
    first=True
    for _ in range(6000):
        if path.exists():
            link=path.read_text().strip()
            if approved_url(link):
                path.unlink()
                if first:
                    output(url=link)
                    first=False
                else:
                    continue_login(link)
        time.sleep(.1)

def run(req):
    global ACCOUNT
    ACCOUNT=account_path(req.get('account','default'))
    os.umask(0o077)
    if req['action']=='logout':
        logout(ACCOUNT)
        output(done=True)
        return
    ACCOUNT.mkdir(mode=0o700,exist_ok=True)
    with CLI.open('rb') as f:
        if hashlib.file_digest(f,'sha256').hexdigest()!=DIGEST:
            raise ValueError()
    action=req['action']
    if action=='login':
        (ACCOUNT/'link').unlink(missing_ok=True)
        threading.Thread(target=watch,daemon=True).start()
    p=subprocess.Popen(command(),stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.DEVNULL)
    def send(**msg):
        p.stdin.write((json.dumps(dict(jsonrpc='2.0',**msg))+'\n').encode())
        p.stdin.flush()
    def call(n,method,**params):
        send(id=n,method=method,params=params)
        for line in p.stdout:
            if len(line)>2097152:
                raise ValueError()
            msg=json.loads(line)
            if 'method' in msg and 'id' in msg:
                if msg['method']=='session/request_permission':
                    send(id=msg['id'],result={'outcome':{'outcome':'cancelled'}})
                else:
                    send(id=msg['id'],error={'code':-32601,'message':'Unsupported'})
            elif msg.get('id')==n:
                if 'error' in msg:
                    raise ValueError()
                return msg['result']
            elif n==4 and msg.get('method')=='session/update':
                update=msg['params']['update']
                if update.get('sessionUpdate')=='tool_call':
                    raise ValueError()
                if update.get('sessionUpdate')=='agent_message_chunk' and update['content']['type']=='text':
                    output(delta=update['content']['text'])
        raise ValueError()
    try:
        info=call(1,'initialize',protocolVersion=1,clientCapabilities={},clientInfo={'name':'nitro-build','version':'0.1.0'})
        if action=='probe':
            output(auth=[m['id'] for m in info['authMethods']])
            return
        if action=='login':
            call(2,'authenticate',methodId='oauth-personal')
            output(done=True)
            return
        session=call(2,'session/new',cwd='/work',mcpServers=[])
        available=models(session)
        if not available:
            raise ValueError()
        if action=='models':
            output(models=available)
            return
        model=req['model']
        if model not in available:
            raise ValueError()
        sid=session['sessionId']
        if session.get('models'):
            call(3,'session/set_model',sessionId=sid,modelId=model)
        else:
            option=next(o for o in session['configOptions'] if o.get('category')=='model')
            call(3,'session/set_config_option',sessionId=sid,configId=option['id'],value=model)
        prompt='Respond with the JSON array only. No markdown or tools.\n'+'\n'.join(m['content'] for m in req['messages'])
        result=call(4,'session/prompt',sessionId=sid,prompt=[{'type':'text','text':prompt}])
        if result.get('stopReason')!='end_turn':
            raise ValueError()
        output(done=True)
    finally:
        p.kill()
        p.wait()

if __name__=='__main__':
    try:
        req=json.loads(sys.stdin.readline())
        signal.alarm(600 if req['action']=='login' else 180)
        run(req)
    except Exception:
        output(error='Gemini plan unavailable. Check the isolated Google sign-in and installed CLI.')
        sys.exit(1)
