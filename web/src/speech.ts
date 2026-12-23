export interface Transcript {rms:number;engine?:string;fallback?:boolean;text:string;final:boolean;stop:boolean;samples:number}
export async function listen(receive:(event:Transcript)=>void,failed:(e:unknown)=>void,continuous=false){
  let id=crypto.randomUUID();
  let n=0,finishing=false,closed=false,pending=0;
  const microphone=await navigator.mediaDevices.getUserMedia({audio:{channelCount:1,echoCancellation:true,noiseSuppression:true,autoGainControl:true}});
  let ctx:AudioContext|undefined;
  const close=()=>{
    closed=true;
    for(const track of microphone.getTracks())track.stop();
    void ctx?.close();
  };
  const abort=(error:unknown)=>{if(!closed){close();failed(error);}};
  async function send(body:ArrayBuffer){
    if(closed)return;
    const response=await fetch('/api/audio/'+id+'/'+n++,{method:'POST',headers:{'Content-Type':'application/octet-stream'},body,signal:AbortSignal.timeout(12000)});
    if(!response.ok)throw new Error('Speech engine unavailable');
    const event:Transcript=await response.json();
    if(closed)return;
    if(event.final&&continuous&&!event.stop&&!finishing){
      receive(event);
      if(closed)return;
      id=crypto.randomUUID();n=0;
      await send(new ArrayBuffer(0));
      return;
    }
    if(event.stop||event.final)close();
    receive(event);
  }
  try{
    ctx=new AudioContext({sampleRate:16000});
    if(ctx.sampleRate!==16000)throw new Error('Audio resampling unavailable');
    await ctx.resume();
    await ctx.audioWorklet.addModule('/pcm.js');
    const node=new AudioWorkletNode(ctx,'pcm-capture');
    let queue=send(new ArrayBuffer(0)).catch(abort);
    node.port.onmessage=({data}:{data:Int16Array|null})=>{
      if(closed)return;
      if(++pending>100){abort(new Error('Audio backlog'));return;}
      queue=queue.then(()=>send(data?data.slice().buffer:new ArrayBuffer(0))).catch(abort).finally(()=>pending--);
    };
    microphone.getAudioTracks()[0].onended=()=>abort(new Error('Microphone disconnected'));
    ctx.createMediaStreamSource(microphone).connect(node);
    node.connect(ctx.destination);
    return {close,finish:()=>{finishing=true;node.port.postMessage('finish');}};
  }catch(e){close();throw e;}
}
