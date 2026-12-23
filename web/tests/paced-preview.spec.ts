import {test,expect,chromium} from '@playwright/test';
import path from 'node:path';
import fs from 'node:fs/promises';

// Only run explicitly against an isolated empty local host with synthetic recordings.
if(process.env.NITRO_PACED_DIR)for(let n=30;n<40;n++){
  test('provisional geometry before paced speech ends '+n,async({baseURL})=>{
    const root=process.env.NITRO_PACED_DIR!;
    const wav=path.resolve(root,n+'-paced.wav');
    const pcm=await fs.readFile(wav);
    const data=pcm.indexOf('data');
    expect(data).toBeGreaterThan(0);
    const duration=pcm.readUInt32LE(data+4)/32;
    const browser=await chromium.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader','--use-fake-device-for-media-stream','--use-file-for-fake-audio-capture='+wav+'%noloop']});
    const report=path.join(process.env.NITRO_REPORT_DIR!,String(n));
    await fs.mkdir(report,{recursive:true});
    const ctx=await browser.newContext({baseURL,permissions:['microphone'],recordVideo:{dir:report,size:{width:800,height:450}}});
    try{
      const page=await ctx.newPage();
      await page.addInitScript(()=>{
        const times:{intent?:number;firstFrame?:number;commands:number[]}={commands:[]};
        Object.assign(window,{speechTrace:times});
        const original=window.fetch;
        window.fetch=(url,options)=>{
          if(url==='/api/model'){
            times.commands.push(performance.now());
            if(!times.intent){
              times.intent=performance.now();
              const observe=()=>{if(window.nitroTrace.revision>0)times.firstFrame=performance.now();else requestAnimationFrame(observe)};
              requestAnimationFrame(observe);
            }
          }
          return original(url,options);
        };
      });
      await page.goto('/');
      await expect.poll(()=>page.evaluate(()=>window.nitroTrace.revision)).toBe(0);
      await page.getByText('Continuous',{exact:true}).click();
      const events:unknown[]=[];
      const start=Date.now();
      page.on('request',r=>{if(r.url().endsWith('/api/model'))events.push({ms:Date.now()-start,request:r.postDataJSON().request})});
      page.on('response',r=>{if(r.url().endsWith('/api/model'))events.push({ms:Date.now()-start,status:r.status()})});
      await page.getByLabel('Start voice input').click();
      const frame=await page.waitForFunction(()=>window.nitroTrace.revision>0,null,{timeout:Math.ceil(duration)}).then(()=>Date.now()-start,()=>null);
      await page.waitForTimeout(Math.max(0,duration-(Date.now()-start)));
      const clock=await page.evaluate(()=>(window as any).speechTrace);
      await fs.writeFile(path.join(report,'timing.json'),JSON.stringify({frame,duration,events,clock},null,2));
      await page.getByRole('button',{name:'Cancel',exact:true}).click({timeout:3000});
      expect((await (await page.request.get('/api/scene')).json()).scene.revision).toBe(0);
      expect(frame).not.toBeNull();
      expect(frame!).toBeLessThan(duration);
    }finally{await ctx.close();await browser.close();}
  });
}
