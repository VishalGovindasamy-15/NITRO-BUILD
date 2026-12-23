import type {Transcript} from './speech';
type Result={isFinal:boolean;0:{transcript:string}};
interface Speech {
  lang:string; continuous:boolean;interimResults:boolean;processLocally:boolean;
  start(track:MediaStreamTrack):void;stop():void;abort():void;
  onerror:(e:{error:string})=>void;onend:()=>void;
  onresult:(event:{resultIndex:number;results:ArrayLike<Result>})=>void;
}
interface Engine {
  new():Speech;
  available(options:typeof optionsUS):Promise<string>;
  install(options:typeof optionsUS):Promise<boolean>;
}
const optionsUS={langs:['en-US'],processLocally:true};
export async function edgeListen(receive:(t:Transcript)=>void,failed:(e:unknown)=>void,continuous=false){
  const w=window as Window & {SpeechRecognition?:Engine;webkitSpeechRecognition?:Engine};
  const C=w.SpeechRecognition??w.webkitSpeechRecognition;
  if(!navigator.userAgent.includes('Edg/')||!C||!('processLocally' in C.prototype)||!C.available)
    throw Error('Use Edge Dev with Speech Recognition with on-device model enabled, or choose Parakeet.');
  const status=await C.available(optionsUS);
  if(status!=='available'){
    if(status!=='downloadable'||!C.install||!(await C.install(optionsUS))||await C.available(optionsUS)!=='available')
      throw Error('Edge offline English model is unavailable. Check edge://flags or choose Parakeet.');
  }
  const engine=new C();
  engine.lang='en-US';engine.processLocally=true;engine.interimResults=true;engine.continuous=true;
  if(engine.processLocally!==true)throw Error('Local recognition required.');
  const stream=await navigator.mediaDevices.getUserMedia({audio:true});
  const track=stream.getAudioTracks()[0];
  let closed=false,finishing=false,partial='',next=0;
  let prefix='',timer:ReturnType<typeof setTimeout>|undefined;
  function release(){closed=true;clearTimeout(timer);track.stop();}
  function close(){if(!closed){release();engine.abort();}}
  track.onended=()=>{if(!closed){close();failed(Error('Microphone disconnected'));}};
  function send(text:string,final:boolean){
    const stop=/\bstop\b/i.test(text);
    if(stop||final&&!continuous)close();
    receive({text,final,stop,rms:0,samples:0,engine:'edge-local'});
  }
  engine.onresult=({results})=>{
    if(closed)return;
    clearTimeout(timer);
    while(next<results.length&&results[next].isFinal){
      partial='';
      const sentence=results[next++][0].transcript.trim();
      if(continuous)send(sentence,true);
      else prefix=(prefix+' '+sentence).trim();
      if(closed)return;
    }
    partial=Array.from(results).slice(next).map(r=>r[0].transcript).join(' ').trim();
    if(!continuous)partial=(prefix+' '+partial).trim();
    if(partial)send(partial,false);
    if(!closed&&!continuous&&prefix&&partial===prefix)
      timer=setTimeout(()=>send(prefix,true),1500);
  };
  engine.onerror=e=>{if(!closed){release();failed(Error('Edge speech '+e.error));}};
  engine.onend=()=>{
    if(closed)return;
    if(continuous&&!finishing){partial='';next=0;try{engine.start(track)}catch(e){release();failed(e)}return;}
    release();send(partial,true);
  };
  try{engine.start(track)}catch(e){release();throw e;}
  return {close,finish:()=>{finishing=true;engine.stop();}};
}
