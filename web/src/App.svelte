<script lang="ts">
  import Activity from './Activity.svelte';
  import {events,elapsed,changes,type Run} from './activity';
  let logOpen=$state(false),runs=$state<Run[]>([]);
  let sequence=0,voiceText='';
  let ongoing:Run|undefined;
  const drawings=new WeakMap<Snapshot,()=>void>();
  function ondraw(data:Snapshot){drawings.get(data)?.();drawings.delete(data)}
  function finishRun(run:Run|undefined,status:string){
    if(!run)return;
    run.status=status;run.ended??=elapsed(run);
  }
  function trackDraw(run:Run,data:Snapshot,label:string,terminal=false){
    drawings.set(data,()=>{
      const ms=elapsed(run);
      if(terminal){
        run.final=ms;
        if(run.status==='Rendering')finishRun(run,run.source==='Continuous'?'Draft':'Rendered');
      }else{
        run.preview??=ms;
        run.stages.push({label,ms});
      }
    });
  }
  import Providers from './Providers.svelte';
  let route=$state<{provider:string;model:string;consent:boolean;account?:string}>({provider:'ollama',model:'qwen2.5-coder:7b',consent:false});
  let continuous=$state(false),draftBase=$state<Snapshot|null>(null),job=$state(0);
  let displayed=$state<[number,number]|null>(null),freezing=$state(false);
  async function freeze(){
    capture?.close();listening=false;
    if(!draftBase){message='Stopped. No geometry yet.';return}
    const frame=displayed;
    finishRun(ongoing,'Stopped');
    if(ongoing&&snapshot)ongoing.changes=changes(draftBase,snapshot);
    active?.abort();active=null;
    if(!job&&frame){
      freezing=true;
      try{
        const result=await fetch('/api/freeze',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(frame)});
        const value=await result.json();
        if(!result.ok)throw Error(value.error);
        job=value;
      }catch(e){message=String(e);return}finally{freezing=false;}
    }
    if(job)finishRun(ongoing,'Frozen');
    message=job?'Stopped. Review the frozen draft.':'No completed layer yet. Cancel to revise.';
  }
  let last='',prefix='',finishing=false;
  function stage(text:string){
    if(!snapshot||!text||text===last||freezing)return;
    last=text;
    if(draftBase)finishRun(ongoing,'Superseded');
    draftBase??=snapshot;
    active?.abort();active=null;busy=true;job=0;displayed=null;
    void model(true);
  }
  async function resolve(accept:boolean){
    capture?.close();listening=false;
    active?.abort();active=null;
    snapshot=draftBase;
    draftBase=null;
    await request('/api/resolve',accept?job:0);
    if(message)await reloadAfterFailure(message);
    else if(accept)prompt='';
    finishRun(ongoing,message?'Failed':accept?'Accepted':'Cancelled');
    if(ongoing&&message)ongoing.error=message;
    last='';job=0;
  }
  async function reloadAfterFailure(reason:string){
    await request('/api/scene');message=reason;
  }
  import {edgeListen} from './edge';
  let voice=$state('parakeet');
  import { listen } from './speech';
  import { onDestroy,onMount } from 'svelte';
  import Viewport from './Viewport.svelte';
  import type { Snapshot } from './types';
  let snapshot=$state<Snapshot|null>(null);
  let selected=$state('top');let tab=$state('properties');let drawer=$state(false);let busy=$state(false);let message=$state('');let length=$state(1600);let width=$state(800);let height=$state(40);let script=$state('');
  let layer=$derived(snapshot?.scene.objects[selected]);
  let objects=$derived(Object.values(snapshot?.scene.objects||{}));
  let location=$state([0,0,0]),finish=$state('matte'),tint=$state('#ffffff'),tinted=$state(false),group=$state(false);
  function hex(rgb:number[]){return '#'+rgb.slice(0,3).map(n=>Math.round(255*Math.pow(n,1/2.2)).toString(16).padStart(2,'0')).join('')}
  let moving=$state(false),viewport:Viewport;
  async function download(portable=false){try{await viewport.download(portable)}catch(e){message=String(e)}}
  function patch(finishOnly:boolean){
    if(!snapshot||busy)return;
    const color=tinted?[1,3,5].map(n=>Math.pow(parseInt(tint.slice(n,n+2),16)/255,2.2)):undefined;
    const change=finishOnly?{material:finish,color,group}:{position:location,group};
    void request('/api/layer',{target:selected,base_rev:snapshot.scene.revision,...change});
  }
  function instruction(text:string){
    if(!layer)return text;
    return text.replace(/\b(?:the )?(?:selected|this) (?:layer|part|object|piece)\b/gi,()=>selected)
      .replace(/^(make|move|paint|color|resize|change|set|convert|turn|update) (it|this|its)\b/i,(_,verb)=>verb+' '+selected)
      .replace(/\b(on|near|beside|above|under) (?:it|this)$/i,(_,verb)=>verb+' '+selected);
  }
  function select(id:string){if(id!==selected)group=false;selected=id;const l=snapshot?.scene.objects[id];if(l){location=[...l.transform];finish=l.material||'matte';tint=hex(l.rgba);tinted=false;[length,width,height]=l.geometry.size_mm;script=JSON.stringify({schema:1,op_id:crypto.randomUUID(),base_rev:snapshot!.scene.revision,op:{kind:'set_dimension',target:id,axis:0,value:length,unit:'mm'}},null,2);} }
  async function request(path:string,body?:unknown){busy=true;message='';try{const response=await fetch(path,{method:body===undefined?'GET':'POST',headers:{'content-type':'application/json'},body:body===undefined?undefined:JSON.stringify(body)});const data=await response.json();if(!response.ok)throw new Error(data.error||`Request failed: ${response.status}`);snapshot=data;select(snapshot?.scene.objects[selected]?selected:Object.keys(snapshot?.scene.objects||{})[0]||'top');}catch(error){message=String(error);}finally{busy=false;}}
  function label(id:string){
    if(snapshot?.scene.objects[id]?.owner==='table'&&snapshot.scene.project==='table-fixture'){
      if(id==='top')return 'Tabletop';
      if(/^leg[0-3]$/.test(id))return 'Support '+(Number(id.slice(3))+1);
    }
    return id;
  }
  const shapes=['box','cylinder','ellipsoid'];
  const examples=['robot','drive','pavilion'];
  async function example(name:string){
    if(!snapshot||objects.length||busy||!examples.includes(name))return;
    busy=true;
    try{
      let rev=snapshot.scene.revision;
      const response=await fetch('/examples/'+name+'.json');
      if(!response.ok)throw new Error('Example unavailable');
      const records=await response.json();
      const text=records.map((record:{op:unknown})=>JSON.stringify({
        schema:1,op_id:crypto.randomUUID(),base_rev:rev++,op:record.op
      })).join('\n')+'\n';
      await request('/api/script',{text});
    }catch(e){message=String(e);}finally{busy=false;}
  }
  async function add(shape:string){
    if(!snapshot||busy||!shapes.includes(shape))return;
    let n=objects.length+1;
    while(snapshot.scene.objects[shape+n])n++;
    const target=shape+n;
    const z=objects.reduce((top,l)=>Math.max(top,l.transform[2]+l.geometry.size_mm[2]/2),0)+300;
    let rev=snapshot.scene.revision;
    const ops=[{kind:'create_'+shape,target,size:[600,600,600],unit:'mm',purpose:shape+' primitive'},
      {kind:'move',target,position:[0,0,z],unit:'mm'}];
    const text=ops.map(op=>JSON.stringify({schema:1,op_id:crypto.randomUUID(),base_rev:rev++,op})).join('\n')+'\n';
    await request('/api/script',{text});
    if(snapshot.scene.objects[target])select(target);
  }
  async function create(){if(busy)return;if(window.nitroTrace)window.nitroTrace.pending=performance.now();await request('/api/table',{});selected='top';select(selected);}
  async function undo(){if(busy)return;if(window.nitroTrace)window.nitroTrace.pending=performance.now();await request('/api/undo',{});}
  async function dimensions(){if(!snapshot||!layer)return;const values=[Number(length),Number(width),Number(height)];if(values.some(v=>!Number.isFinite(v)||v<=0)){message='Enter positive dimensions.';return;}let revision=snapshot.scene.revision;const records=values.map((value,axis)=>({schema:1,op_id:crypto.randomUUID(),base_rev:revision++,op:{kind:'set_dimension',target:selected,axis,value,unit:'mm'}}));window.nitroTrace.pending=performance.now();await request('/api/script',{text:records.map(r=>JSON.stringify(r)).join('\n')+'\n'});}
  async function applyScript(){try{const records=script.trim().startsWith('[')?JSON.parse(script):[JSON.parse(script)];window.nitroTrace.pending=performance.now();await request('/api/script',{text:records.map((r:unknown)=>JSON.stringify(r)).join('\n')+'\n'});}catch(error){message=String(error);}}
  let prompt=$state('');
  let active=$state<AbortController|null>(null);
  let previews=$state(0),stageName=$state('');
  let cameraView=$state('fit');
  let viewRequest=$state<{name:string}|undefined>();
  function view(name:string){cameraView=name;viewRequest={name}}
  function nextFrame(signal:AbortSignal){
    return new Promise<void>(resolve=>{
      // Allow an actual render between records, even if several arrived together.
      const start=performance.now();
      function paint(t:number){if(signal.aborted||t-start>=65)resolve();else requestAnimationFrame(paint);}
      requestAnimationFrame(paint);
    });
  }
  let level=$state(0);
  let focus=$state<{ids:string[]}|undefined>();
  let listening=$state(false), opening=$state(false), unavailable=$state(false);
  let capture:Awaited<ReturnType<typeof listen>>|undefined;
  let disposed=false;
  function failure(e:unknown){
    listening=false;unavailable=true;
    message=e instanceof DOMException&&e.name==='NotAllowedError'?'Microphone permission denied. Type your instruction or retry.':'Voice input unavailable. '+String(e);
  }
  async function mic(){
    if(opening)return;
    if(listening){finishing=true;capture?.finish();return;}
    if(busy)return;
    finishing=false;prefix='';last='';
    level=0;opening=true;message='';unavailable=false;
    const previous=prompt;
    try{
      capture=await (voice==='edge'?edgeListen:listen)(event=>{
        level=Math.min(100,Math.round(700*event.rms));
        if(event.stop){
          if(continuous){void freeze();return;}
          active?.abort();prompt=previous;message='Stopped by voice.';listening=false;return;
        }
        if(continuous){
          if(event.text){
            prompt=(prefix+' '+event.text).trim();
            if(prompt.length>1024){active?.abort();active=null;job=0;capture?.close();listening=false;message='Instruction too long. Cancel and try a shorter request.';return;}
            if(event.final||prompt.split(/\s+/).length>=3)stage(prompt);
            if(event.final)prefix=prompt;
          }
          if(event.final&&finishing)listening=false;
          return;
        }
        if(event.text){prompt=event.text;voiceText=prompt;}
        if(event.final){
          listening=false;
          message=event.text?((event.engine==='parakeet-unified-en-0.6b'||event.engine==='edge-local')?'Review the draft, then select Build.':'Review the live transcript. Final recognition unavailable.'):'No speech detected.';
        }
      },e=>{if(!continuous)prompt=previous;failure(e);},continuous);
      if(disposed)capture.close();else listening=true;
    }catch(e){failure(e);}finally{opening=false;}
  }
  onDestroy(()=>{disposed=true;capture?.close();});
  async function model(draft=false){
    if((!draft&&(listening||opening||busy))||!snapshot||!prompt.trim())return;
    const resolved=instruction(prompt);
    runs.unshift({id:++sequence,time:new Date().toISOString(),start:performance.now(),input:prompt,
      request:resolved,source:draft?'Continuous':voiceText===prompt?'Voice':'Typed',
      provider:route.provider,model:route.model,status:'Submitted',output:'',providerUsed:false,stages:[],changes:[]});
    voiceText='';
    if(runs.length>50)runs.pop();
    const run=runs[0];
    ongoing=run;
    if(prompt.includes('[check coordinates]')){
      message='Enter three explicit coordinates and the unit before building.';
      run.error=message;finishRun(run,'Failed');return;
    }
    const controller=new AbortController();
    active=controller;busy=true;message='';previews=0;stageName='';
    const original=draftBase??snapshot;
    try{
      const response=await fetch('/api/model',{method:'POST',headers:{'content-type':'application/json'},
        body:JSON.stringify({...route,draft,activity:true,request:resolved,base_rev:original.scene.revision}),signal:controller.signal});
      if(!response.ok||!response.body)throw new Error((await response.json()).error||'Model request failed');
      const reader=response.body.pipeThrough(new TextDecoderStream()).pipeThrough(events(run,controller.signal)).getReader();
      const meshes={...original.meshes};
      const visible=snapshot.scene.objects;
      const previousCount=Object.keys(visible).length;
      for(;;){
        const {value,done}=await reader.read();
        if(active!==controller)return;
        if(done)throw new Error('Incomplete model stream');
        controller.signal.throwIfAborted();
        const event=value;
        if(event.draft||event.final){
          run.status='Rendering';
          run.changes=changes(original,event.draft??event.final);
        }
        if(event.error)throw new Error(event.error);
        if(event.draft){
          snapshot=event.draft;job=event.job;
          trackDraw(run,snapshot!,'Draft',true);
          focus={ids:Object.keys(event.draft.scene.objects).filter(id=>!original.scene.objects[id])};
          return;
        }
        if(event.final){
          snapshot=event.final;trackDraw(run,snapshot!,'Final',true);
          const ids=Object.keys(event.final.scene.objects);
          const added=ids.filter(id=>!original.scene.objects[id]);
          if(added.length)focus={ids:added.some(id=>event.final.scene.objects[id].detail==='plume')?ids:added};
          select(added.find(id=>id.startsWith('table_top')||id.startsWith('base'))??added[0]??(event.final.scene.objects[selected]?selected:ids[0]??''));
          prompt='';return;
        }
        if(event.preview){
          Object.assign(meshes,event.preview.meshes);
          const incoming=event.preview.scene.objects;
          if(draft&&Object.keys(incoming).length<previousCount&&(event.provisional||Object.keys(incoming).every(id=>visible[id]?.mesh_hash===incoming[id].mesh_hash&&String(visible[id].transform)===String(incoming[id].transform))))continue;
          if(draft)displayed=[event.job,event.frame];
          snapshot={...event.preview,meshes};
          const ids=Object.keys(event.preview.scene.objects).filter(id=>!original.scene.objects[id]);
          previews++;stageName=event.layer||ids.at(-1)||'Update';
          trackDraw(run,snapshot!,stageName);
          if(ids.length&&previews===1)focus={ids};
          await nextFrame(controller.signal);
        }
      }
    }catch(error){
      if(active!==controller)return;
      snapshot=original;
      finishRun(run,controller.signal.aborted?'Stopped':'Failed');
      if(!controller.signal.aborted)run.error=String(error);
      if(draft){displayed=null;message=String(error);return;}
      await request('/api/scene');
      message=controller.signal.aborted?'Stopped. Current scene reloaded.':String(error);
    }finally{if(active===controller){active=null;busy=draft;}}
  }
  function panel(name:string){logOpen=false;if(drawer&&tab===name){drawer=false;}else{tab=name;drawer=true;}}
  function keyboard(event:KeyboardEvent){if((event.ctrlKey||event.metaKey)&&event.key==='z'&&!(event.target instanceof HTMLInputElement)&&!(event.target instanceof HTMLTextAreaElement)){event.preventDefault();if(snapshot?.can_undo)void undo();}if(event.key==='Escape'){drawer=false;logOpen=false;}}
  onMount(()=>{void request('/api/scene');let start=0;let fromFooter=false;
    const down=(e:PointerEvent)=>{start=e.clientY;fromFooter=!!(e.target as Element).closest('footer');};
    const up=(e:PointerEvent)=>{if(fromFooter&&start-e.clientY>40){tab='properties';drawer=true;}};
    window.addEventListener('pointerdown',down);window.addEventListener('pointerup',up);
    return()=>{window.removeEventListener('pointerdown',down);window.removeEventListener('pointerup',up);};});
</script>
<svelte:window onkeydown={keyboard}/>
<div class="studio">
  <header><a class="brand" href="/" aria-label="NITRO BUILD home"><span class="brand-mark">N</span><strong>NITRO<span>BUILD</span></strong></a><span class="divider"></span><div class="project">Untitled studio <span>{route.provider==='ollama'?'LOCAL SESSION':'CLOUD MODEL'}</span></div><div class="header-actions"><span class="connection"><i></i> {snapshot?'Connected':message?'Unavailable':'Connecting'}</span><button class="secondary activity-toggle" aria-label="Generation log" aria-expanded={logOpen} onclick={()=>{drawer=false;logOpen=!logOpen}}>Log</button><button class="secondary undo" onclick={undo} disabled={!snapshot?.can_undo||busy} aria-label="Undo">↶ <span>Undo</span></button><select aria-label="Add shape" disabled={!snapshot||busy} onchange={(event)=>{void add(event.currentTarget.value);event.currentTarget.value='';}}><option value="">＋ Shape</option>{#each shapes as shape}<option value={shape}>{shape}</option>{/each}</select><button class="secondary example" onclick={create} disabled={busy} aria-label="Create table">Table demo</button></div></header>
  <main class={{logging:logOpen}}>
    {#if logOpen}<Activity {runs} close={()=>logOpen=false} clear={()=>runs=[]}/>{/if}
    <aside class={['layers-panel',{'mobile-open':drawer&&tab==='layers'}]}><button class="close-panel" aria-label="Close layers panel" onclick={()=>drawer=false}>×</button><div class="panel-heading"><span>SCENE</span><span class="count">{objects.length}</span></div><div class="scene-title">◈ &nbsp; Workspace</div>{#each objects as object}<button class={['layer-row',{selected:selected===object.id}]} onclick={()=>select(object.id)}><span class="cube">◇</span><span>{label(object.id)}</span><span class="layer-dot" style:background={hex(object.rgba)}></span></button>{/each}{#if !objects.length}<p class="muted empty-layers">Your layers will appear here.<br>Add a shape or apply a recipe.</p>{/if}<div class="layers-foot"><span>◇</span> Independent, editable parts</div></aside>
    <section class="canvas-region" aria-label="Model workspace"><Viewport {ondraw} bind:this={viewport} moving={moving&&!busy&&!listening} onmove={v=>{location=v;patch(false)}} {viewRequest} {focus} {snapshot} {selected} onselect={select} onerror={(text)=>message=text}/><div class="viewport-top"><select class="engine" aria-label="Camera view" value={cameraView} onchange={e=>view(e.currentTarget.value)}>
        <option value="fit">Orbit · Fit all</option><option value="selected">Focus layer</option>
        <option value="inside">Inside · Walk</option><option value="cutaway">Cutaway</option><option value="top">Top</option><option value="bottom">Bottom</option>
        <option value="front">Front</option><option value="back">Back</option><option value="left">Left</option><option value="right">Right</option>
      </select><Providers bind:route disabled={busy||listening||opening}/><select aria-label="Voice engine" title="Voice engine" class="engine" bind:value={voice} disabled={busy||listening||opening}><option value="parakeet">Parakeet</option><option value="edge">Edge offline</option></select></div>
      {#if layer}
        <div class="artifact-tools">
          <button class="secondary" disabled={busy||listening} aria-pressed={moving} onclick={()=>moving=!moving}>{moving?'Finish move':'Move'}</button>
          <button class="secondary" disabled={busy||listening} aria-pressed={group} onclick={()=>group=!group}>{group?'Assembly':'Layer'}</button>
          <button class="secondary" disabled={busy||listening} onclick={()=>download()}>Export GLB</button>
          <button class="secondary" disabled={busy||listening} onclick={()=>download(true)}>Artifact</button>
        </div>
      {/if}
      {#if !objects.length}<div class="welcome"><div class="eyebrow">YOUR NEXT IDEA, IN DIMENSIONS</div><h1>What will<br>you build?</h1><p>Start with a shape or explore an editable model.</p><div class="shapes">{#each shapes as shape}<button class="primary" disabled={!snapshot||busy} onclick={()=>add(shape)}>Add {shape}</button>{/each}</div>
    <div class="examples"><span>EXAMPLES</span>{#each examples as name}<button disabled={busy||!snapshot} onclick={()=>example(name)}>{name}</button>{/each}</div></div>{/if}{#if active&&previews}<div class="live-stage">Layer {previews} · {stageName}</div>{/if}
      <div class="orientation" aria-label="Y-up viewport orientation"><span class="axis-y">Y ↑</span><span class="axis-z">Z ↙</span><span class="axis-x">X →</span></div><form class="model-bar" onsubmit={(event)=>{event.preventDefault();void model();}}>
      <input aria-label="Modeling instruction" placeholder="Describe an object…" maxlength="1024" bind:value={prompt} disabled={busy}/>
      {#if draftBase}
        {#if listening}<button class="secondary" type="button" onclick={freeze}>Stop</button>{/if}
        <button type="button" class="secondary" disabled={freezing} onclick={()=>resolve(false)}>Cancel</button>
        <button type="button" class="primary" disabled={!job||!!active||freezing} onclick={()=>resolve(true)}>{active?'Drafting…':'Accept'}</button>
      {:else if active}<span role="status">{previews?'Preview '+previews:'Working…'}</span><button class="secondary" type="button" onclick={()=>active?.abort()}>Stop</button>
      {:else}<button class="primary" disabled={!snapshot||busy||listening||opening||!prompt.trim()}>Build</button>{/if}
    </form><div class="viewport-bottom"><span>{cameraView==='inside'?'Drag to look · WASD to walk · Q/E up or down':'Drag to orbit · Scroll to zoom'}</span><span>REV {snapshot?.scene.revision??0}</span></div></section>
    <aside class={['inspector',{'mobile-open':drawer&&tab!=='layers'}]}><button class="close-panel" aria-label="Close properties panel" onclick={()=>drawer=false}>×</button><div class="inspector-tabs"><button class={{active:tab==='properties'}} onclick={()=>tab='properties'}>Properties</button><button class={{active:tab==='script'}} onclick={()=>tab='script'}>Script</button></div>{#if tab==='script'}<div class="inspector-content"><div class="eyebrow">EDITABLE RECIPE</div><h2>Build with precision.</h2><p class="muted">Review and edit a typed operation.</p><textarea aria-label="Modeling recipe" bind:value={script} spellcheck="false"></textarea><button class="primary full" onclick={applyScript} disabled={busy||!snapshot}>Apply recipe</button></div>{:else if layer}<div class="inspector-content"><div class="eyebrow">SELECTED LAYER</div><h2>{label(selected)}</h2><p class="purpose">{layer.purpose}</p><p class="layer-meta">{layer.detail||layer.geometry.recipe} · {layer.material||'matte'} · {layer.locked?'Locked':'Editable'}</p><div class="section-label">DIMENSIONS <span>mm</span></div><label>Length (mm)<div class="number-field"><input type="number" min="1" bind:value={length}/><span>mm</span></div></label><label>Width (mm)<div class="number-field"><input type="number" min="1" bind:value={width}/><span>mm</span></div></label><label>Height (mm)<div class="number-field"><input type="number" min="1" bind:value={height}/><span>mm</span></div></label><button class="primary full" onclick={dimensions} disabled={busy}>Apply dimensions</button><div class="detail-block">
        <div class="section-label">SURFACE <span>{layer.geometry.recipe}</span></div>
        <div class="finish-row">
          <select aria-label="Surface material" disabled={busy} bind:value={finish} onchange={()=>tinted=false}>
            {#each ['matte','glass','metal','brass','wood','fabric','leather','ceramic','plastic','stone'] as name}
              <option value={name}>{name}</option>
            {/each}
          </select>
          <input aria-label="Surface color" disabled={busy} type="color" bind:value={tint} oninput={()=>tinted=true}/>
        </div>
        <button class="secondary full" onclick={()=>patch(true)} disabled={busy}>Apply finish</button>
        <div class="section-label">POSITION <span>mm · center</span></div>
        <div class="position-row">
          {#each ['X','Y','Z'] as axis,i}<label>{axis}<input type="number" disabled={busy} aria-label={'Position '+axis+' (mm)'} bind:value={location[i]}/></label>{/each}
        </div>
        <label class="move-group"><input type="checkbox" bind:checked={group}/> Move assembly</label>
        <button class="secondary full" onclick={()=>patch(false)} disabled={busy||location.some(n=>!Number.isFinite(n))}>Apply placement</button>
        <div class="section-label">RELATIONSHIPS</div>
        <p>Owner · {layer.owner}</p>
        {#if layer.parent}<p>Parent · {label(layer.parent)}</p>{/if}
        <p>{layer.owned_properties.join(' · ')}</p>
        {#if layer.spatial_binding}<p>{layer.spatial_binding}</p>{/if}
        {#each objects.filter(o=>o.prerequisites.includes(selected)) as dependent}
          <button class="related" aria-label={'Select dependent '+dependent.id} onclick={()=>select(dependent.id)}>Supports {label(dependent.id)}</button>
        {/each}
        <p>{layer.prerequisites.length?`Depends on ${layer.prerequisites.join(', ')}`:'No prerequisites'}</p><div class="section-label">VALIDATION</div><p class="valid">✓ &nbsp; {layer.validation.join(', ')}</p></div></div>{:else}<div class="inspector-content"><div class="eyebrow">YOUR WORKSPACE</div><h2>Every part has<br>a purpose.</h2><p class="muted">Select a layer to inspect its dimensions, recipe and relationships.</p></div>{/if}</aside>
  </main>
  {#if message}<div role="alert" class="error">{message}<button onclick={()=>message=''} aria-label="Dismiss message">×</button></div>{/if}
  <footer><div class="voice-slot"><button class={["mic",{recording:listening}]} style:box-shadow={listening?"0 0 0 "+(3+level/10)+"px #ff4d5e55":""} onclick={mic} disabled={opening||(!listening&&busy)} aria-label={listening?'Finish voice input':unavailable?'Voice input unavailable':'Start voice input'} title={listening?'Finish recording':'Speak a modeling instruction'}><svg width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" aria-hidden="true"><rect x="9" y="2" width="6" height="12" rx="3"/><path d="M5 10v2a7 7 0 0 0 14 0v-2M12 19v3M8 22h8"/></svg></button><div><strong>{listening?'Recording…':'Voice input'}</strong><span>{listening?voice==='edge'?'Finish':'Finish · '+level+'%':opening?'Connecting…':unavailable?'Tap to retry':voice==='edge'?'Edge · English':'Parakeet · English'}</span></div></div><button class="continuous" aria-pressed={continuous} disabled={busy||opening||listening} onclick={()=>continuous=!continuous}>Continuous</button><nav class="mobile-tabs"><button onclick={()=>panel('layers')}>Layers</button><button onclick={()=>panel('properties')}>Properties</button><button onclick={()=>panel('script')}>Script</button></nav><div class="footer-note">Precision geometry. Room to explore.</div><span class="local-tag">● &nbsp; {route.provider==='ollama'?'On this device':'Cloud model'}</span></footer>
</div>
