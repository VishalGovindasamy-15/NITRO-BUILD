import type {Snapshot} from './types';

export type Run={
  id:number; time:string; start:number; input:string; request:string; source:string;
  provider:string; model:string; status:string; output:string; error?:string;
  providerUsed:boolean; firstMs?:number; streamMs?:number; processingMs?:number;
  hostMs?:number; received?:number; preview?:number; final?:number; ended?:number;
  stages:{label:string;ms:number}[]; changes:string[];
};
export const elapsed=(run:Run)=>performance.now()-run.start;
export function changes(before:Snapshot,after:Snapshot){
  const list:string[]=[];
  for(const [id,p] of Object.entries(after.scene.objects)){
    const old=before.scene.objects[id];
    if(!old||JSON.stringify(old)!==JSON.stringify(p)){
      list.push((old?'Edited ':'Added ')+id+' · '+(p.detail||p.geometry.recipe)+' · '+(p.material||'matte')+' · '+p.geometry.size_mm.join(' × ')+' mm · ('+p.transform.join(', ')+')');
    }
  }
  return list;
}

// Read model deltas separately from paced geometry playback.
export function events(run:Run,signal:AbortSignal){
  let buffer='';
  return new TransformStream<string,any>({
    transform(chunk,sink){
      if(signal.aborted)return;
      buffer+=chunk;
      const lines=buffer.split('\n');buffer=lines.pop()!;
      for(const line of lines){
        if(!line.trim())continue;
        const event=JSON.parse(line);
        const a=event.activity;
        if(a){
          run.providerUsed=true;
          if(a.kind==='start')run.status='Generating';
          if(a.delta)run.output=(run.output+a.delta).slice(0,8192);
          if(typeof a.firstMs==='number')run.firstMs=a.firstMs;
          if(a.kind==='end'){
            run.streamMs=a.streamMs;run.processingMs=a.processingMs;run.status='Building';
          }
        }else{
          if(event.final||event.draft||event.error){
            run.hostMs=event.hostMs;run.received=elapsed(run);
          }
          sink.enqueue(event);
        }
      }
    }
  },undefined,{highWaterMark:52});
}
