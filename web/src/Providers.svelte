<script lang="ts">
  import {endpointReady,endpointIdentity,ENDPOINT_PRESETS} from './openbot';
  type Route={provider:string,model:string,consent:boolean};
  let {route=$bindable(),disabled}:{route:Route,disabled:boolean}=$props();
  const local={provider:'ollama',model:'qwen2.5-coder:7b',consent:false};
  const endpoints:Record<string,string>={antigravity:'https://accounts.google.com',google:ENDPOINT_PRESETS.google.baseUrl,ollama:'http://127.0.0.1:11434',openai:'https://api.openai.com/v1'};
  let dialog:HTMLDialogElement;
  let providers=$state<{id:string,name:string,summary:string}[]>([]);
  let provider=$state('antigravity'),key=$state(''),model=$state(''),error=$state('');
  let models=$state<string[]>([]),consent=$state(false),busy=$state(false);
  let connected=$state<Record<string,boolean>>({});
  let ready=$derived(endpointReady(endpointIdentity(endpoints[provider]),model,provider!=='ollama','',!!connected[provider]));
  function choose(id:string){
    provider=id;models=[];model='';error='';key='';consent=false;
  }
  async function api(action:string){
    const res=await fetch('/api/providers',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({action,provider,key:provider==='google'&&key.trim()&&action==='models'?key.trim():undefined})});
    const data=await res.json();
    if(!res.ok)throw new Error(data.error);
    return data;
  }
  async function run(action:string){
    busy=true;error='';
    let popup:Window|null=null;
    try{
      if(action==='login'){
        popup=window.open('about:blank','_blank');
        if(!popup)throw new Error('Allow the sign-in window and retry.');
        popup.opener=null;
        popup.location.replace((await api('login')).url);
        action='status';
      }
      if(action==='status'){
        for(;;){
          const s=await api('status');
          providers=s.providers;connected={antigravity:s.antigravity,google:s.google,openai:s.openai};
          if(!popup||!s.waiting||!dialog.open){if(popup&&s.error)error=s.error;break;}
          await new Promise(resolve=>setTimeout(resolve,1200));
        }
      }else if(action==='disconnect'){
        await api(action);
        if(route.provider===provider)route={...local};
        connected[provider]=false;choose(provider);
      }else{
        const data=await api('models');
        models=data.models;
        const preferred=provider===route.provider?route.model:provider==='google'?ENDPOINT_PRESETS.google.model:local.model;
        model=models.includes(preferred)?preferred:models[0];
        connected[provider]=true;
      }
    }catch(e){error=String(e);popup?.close();}
    finally{busy=false;key='';}
  }
</script>
<button class="picker" aria-label="Manage providers" title={"Manage providers · "+route.model} disabled={disabled||busy} onclick={()=>{choose('antigravity');dialog.showModal();void run('status')}}>{route.provider==='ollama'?'Local':(route.provider==='google'||route.provider==='antigravity')?'Gemini':'ChatGPT'} · {route.model} ▾</button>
<dialog bind:this={dialog} onclose={()=>key=''} aria-label="Model providers">
  <button class="close" aria-label="Close providers" onclick={()=>dialog.close()}>×</button>
  <h2>Model providers</h2>
  {#each providers as p}
    <button class={{chosen:provider===p.id}} disabled={busy} onclick={()=>choose(p.id)}>{p.name}</button>
  {/each}
  <p>{providers.find(p=>p.id===provider)?.summary??'Loading providers…'}</p>
  {#if provider==='google'}
    <p>Gemini subscriptions do not supply API access here. <a href={ENDPOINT_PRESETS.google.keyUrl} rel="noreferrer" target="_blank">{ENDPOINT_PRESETS.google.keyLink}</a></p>
    {#if !connected.google}<input aria-label="Gemini API key" placeholder="Gemini API key" type="password" autocomplete="off" bind:value={key}/>{/if}
  {/if}
  {#if connected[provider]&&provider!=='ollama'}
    <button disabled={busy} onclick={()=>run('disconnect')}>Disconnect</button>
  {/if}
  {#if provider==='antigravity'&&!connected.antigravity}
    <button disabled={busy} onclick={()=>run('login')}>Sign in with Google</button>
    <button disabled={busy} onclick={()=>run('models')}>Use saved sign-in</button>
  {:else if provider==='openai'&&!connected.openai}
    <button disabled={busy} onclick={()=>run('login')}>Sign in with ChatGPT</button>
  {:else}
    <button disabled={busy||(provider==='google'&&!connected.google&&!key.trim())} onclick={()=>run('models')}>Load models</button>
  {/if}
  {#if models.length}
    <select aria-label="Available models" bind:value={model}>{#each models as m}<option>{m}</option>{/each}</select>
  {/if}
  {#if provider!=='ollama'}
    <p>{provider==='antigravity'?'Google CLI saves sign-in in a separate local profile. Disconnect stops use in this session.':'Credentials stay in memory until disconnect or server shutdown.'}</p>
    <label><input type="checkbox" bind:checked={consent}/> Send instructions, scene context and live text drafts to this provider. Audio stays local. API charges may apply.</label>
  {/if}
  {#if busy}<p>Connecting…</p>{/if}
  {#if error}<p role="alert">{error}</p>{/if}
  <button class="primary" disabled={!ready||busy||(provider!=='ollama'&&!consent)} onclick={()=>{route={provider,model,consent};dialog.close()}}>Use model</button>
</dialog>
<style>
.picker{pointer-events:auto;max-width:42vw;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
dialog{pointer-events:auto;margin:auto;background:#1c222d;color:#edf1f9;border:1px solid #454f60;width:min(450px,94vw);padding:22px;border-radius:16px;font-size:14px;line-height:1.5}
dialog::backdrop{background:#080c14ac}
button:not(.primary),select,input[type=password]{border:1px solid #445063;background:#242d3a;color:white;border-radius:8px;padding:10px;font-size:12px}
button.chosen,a{color:#c4f575;border-color:#c4f575}
.close{float:right}
p,select,input[type=password],h2{margin:12px 0}
select,input[type=password],.primary{width:100%}
label{display:block;font-size:13px;color:#cfd8e6}
.primary{margin-top:16px}
</style>
