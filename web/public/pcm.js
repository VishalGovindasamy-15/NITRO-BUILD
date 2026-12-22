class PcmCapture extends AudioWorkletProcessor {
  constructor(){
    super();
    this.buffer=new Int16Array(1600);
    this.offset=0;
    this.port.onmessage=()=>{this.flush();this.port.postMessage(null);this.done=true;};
  }
  flush(){
    if(this.offset)this.port.postMessage(this.buffer.slice(0,this.offset));
    this.offset=0;
  }
  process(inputs){
    if(this.done)return false;
    for(const x of inputs[0]?.[0]??[]){
      this.buffer[this.offset++]=Math.round(32767*Math.max(-1,Math.min(1,x)));
      if(this.offset===this.buffer.length)this.flush();
    }
    return true;
  }
}
registerProcessor('pcm-capture',PcmCapture);
