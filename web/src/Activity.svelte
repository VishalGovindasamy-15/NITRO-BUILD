<script lang="ts">
  import {onMount,tick} from 'svelte';
  import type {Run} from './activity';
  let {runs,close,clear}:{runs:Run[];close:()=>void;clear:()=>void}=$props();
  let history=$state(false),picked=$state<number>(),now=$state(performance.now());
  let run=$derived(runs.find(r=>r.id===picked)??runs[0]);
  let output=$state<HTMLPreElement>();
  let follow=true;
  const duration=(ms?:number)=>ms===undefined?'—':ms<1000?Math.round(ms)+' ms':(ms/1000).toFixed(2)+' s';
  onMount(()=>{const timer=setInterval(()=>now=performance.now(),100);return()=>clearInterval(timer)});
  $effect(()=>{
    if(run?.output&&output&&follow)void tick().then(()=>{if(output)output.scrollTop=output.scrollHeight});
  });
  function download(){
    const url=URL.createObjectURL(new Blob([JSON.stringify(runs,null,2)],{type:'application/json'}));
    const a=document.createElement('a');a.href=url;a.download='nitro-activity.json';a.click();
    setTimeout(()=>URL.revokeObjectURL(url),30000);
  }
</script>
<section class="activity" aria-label="Generation activity">
  <div class="bar"><strong>Generation log</strong><button aria-label="Close generation log" onclick={close}>✕</button></div>
  <div class="switch">
    <button aria-pressed={!history&&picked===undefined} onclick={()=>{history=false;picked=undefined;follow=true}}>Live</button>
    <button aria-pressed={history||picked!==undefined} onclick={()=>history=true}>History · {runs.length}</button>
  </div>
  <div class="body">
    {#if !runs.length}
      <p>Submit a modeling request to see its input, output and render times here.</p>
    {:else if history}
      {#each runs as item (item.id)}
        <button class="entry" onclick={()=>{picked=item.id;history=false;follow=true}}>
          <small>{new Date(item.time).toLocaleTimeString()} · {item.source} · {item.status}</small>
          <span>{item.input}</span>
          <small>{item.changes.length} layer changes · {duration(item.final??item.ended)}</small>
        </button>
      {/each}
    {:else if run}
      {#key run.id}
        {#if picked!==undefined}<button class="back" onclick={()=>history=true}>← All requests</button>{/if}
        <div class="row"><b>{run.status}</b><strong>{duration(run.final??run.ended??Math.max(0,now-run.start))}</strong></div>
        <small>{new Date(run.time).toLocaleTimeString()} · {run.source}</small>
        <h3>Input</h3><p>{run.input}</p>
        {#if run.request!==run.input}<small>Resolved instruction</small><p>{run.request}</p>{/if}
        <h3>Model output</h3>
        {#if run.providerUsed}
          <small>{run.provider} · {run.model}</small>
          <pre bind:this={output} onscroll={e=>{const el=e.currentTarget;follow=el.scrollHeight-el.scrollTop-el.clientHeight<30}}>{run.output||'Waiting for output…'}</pre>
        {:else if run.hostMs!==undefined&&run.changes.length}
          <p>Local geometry · No model call</p>
        {:else}<small>{run.ended!==undefined?'No model output':'Waiting for the host…'}</small>{/if}
        {#if run.error}<p class="problem">{run.error}</p>{/if}
        <h3>Timing</h3>
        {#if run.providerUsed}
          <div class="row">First model text<span>{duration(run.firstMs)}</span></div>
          <div class="row">Model stream<span>{duration(run.streamMs)}</span></div>
          <div class="row">Processing during stream<span>{duration(run.processingMs)}</span></div>
        {/if}
        <div class="row">Host processing<span>{duration(run.hostMs)}</span></div>
        <div class="row">First 3D render<span>{duration(run.preview??run.final)}</span></div>
        <div class="row">Final response received<span>{duration(run.received)}</span></div>
        <div class="row">Response to render<span>{duration(run.final!==undefined&&run.received!==undefined?run.final-run.received:undefined)}</span></div>
        <div class="row total">Input to final render<span>{duration(run.final)}</span></div>
        <small>Model times start at provider call. Render times start at submission and end at WebGL draw submission. Stages can overlap.</small>
        {#if run.stages.length}
          <details><summary>Layer timeline · {run.stages.length}</summary>
          {#each run.stages as stage}<div class="row">{stage.label}<span>{duration(stage.ms)}</span></div>{/each}
          </details>
        {/if}
        {#if run.changes.length}
          <h3>Scene output · {run.changes.length}</h3>
          {#each run.changes as change}<p class="part">{change}</p>{/each}
        {/if}
      {/key}
    {/if}
  </div>
  <div class="bottom"><small>Last 50 · This tab until reload</small><button disabled={!runs.length} onclick={download}>Save JSON</button><button disabled={!runs.length} onclick={()=>{picked=undefined;clear()}}>Clear</button></div>
</section>
<style>
.activity{position:absolute;z-index:18;inset:0 0 0 auto;width:min(390px,100%);display:flex;flex-direction:column;background:#171c26;color:#e7ebf5;border-left:1px solid #323948;box-shadow:-12px 0 32px #080b112e;font-size:13px;animation:slide .16s ease-out}
@keyframes slide{from{transform:translateX(100%)}}
@media(prefers-reduced-motion:reduce){.activity{animation:none}}
.bar,.row,.bottom,.switch{display:flex;align-items:center;justify-content:space-between;gap:8px}
.bar{padding:12px 16px;font-size:16px}.bottom{border-top:1px solid #343b49;padding:9px 12px}.bottom small{flex:1}
button{background:#262e3c;border-radius:7px;padding:9px 11px;color:inherit;font-size:12px;cursor:pointer}
.switch{padding:0 16px 12px;border-bottom:1px solid #343b49}.switch button{flex:1}
button[aria-pressed=true],b,.total,summary{color:#daff75}button[aria-pressed=true]{background:#303a26}
.body{overflow:auto;min-height:0;flex:1;padding:16px;overflow-wrap:anywhere}
.row{padding:5px 0;font-variant-numeric:tabular-nums}.row span{white-space:nowrap}
small{color:#a5b2c6;font-size:11px;line-height:1.5}h3{font-size:10px;text-transform:uppercase;letter-spacing:1.6px;color:#a7b5ce;margin:18px 0 7px}
p,pre{margin:5px 0 10px;white-space:pre-wrap;line-height:1.5}
pre{background:#10141b;padding:12px;border-radius:8px;max-height:190px;overflow:auto;color:#b5e7de;font-size:12px;word-break:break-word}
.entry{width:100%;display:grid;text-align:left;gap:6px;margin-bottom:9px}.entry span{white-space:pre-wrap;font-size:14px}
.problem{color:#ffa595}.part{font-size:12px;border-top:1px solid #343b49;padding-top:8px}
details{margin-top:15px}summary{cursor:pointer}.back{margin-bottom:10px}
@media(min-width:901px){.activity{position:relative;order:3;width:clamp(310px,30vw,390px);flex-shrink:0}}
@media(max-width:900px){.activity{bottom:106px}}
@media(max-height:490px){.activity{bottom:0}}
</style>
