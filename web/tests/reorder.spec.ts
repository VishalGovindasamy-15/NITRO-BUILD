import {test,expect} from '@playwright/test';
import fs from 'node:fs/promises';
import path from 'node:path';
test('100 late mesh deliveries never replace the corrected rendered revision',async({page,context})=>{
  test.setTimeout(120000);
  await context.grantPermissions(['microphone']);
  const post=async(path:string,data:unknown)=>{
    const r=await page.request.post('/api/'+path,{data});
    expect(r.ok()).toBeTruthy();return r.json();
  };
  const old=await post('table',{});
  const next=await post('script',{text:JSON.stringify({schema:1,base_rev:old.scene.revision,op_id:'race-resize',op:{kind:'set_dimension',target:'top',axis:0,value:1400,unit:'mm'}})+'\n'});
  expect(old.scene.objects.top.geometry.size_mm[0]).toBe(1600);
  expect(next.scene.objects.top.geometry.size_mm[0]).toBe(1400);
  expect(next.scene.objects.leg0.mesh_hash).toEqual(old.scene.objects.leg0.mesh_hash);
  const state=await post('undo',{});
  await page.addInitScript(({old,next})=>{
    const original=window.fetch;
    const frames:number[][]=[];
    Object.assign(window,{framesLog:frames});
    let release:()=>void,wait=Promise.resolve(),i=0;
    const frame=()=>new Promise<void>(resolve=>requestAnimationFrame(()=>resolve()));
    window.fetch=async(url,opts)=>{
      if(String(url).startsWith('/api/audio/')){
        await wait;
        const n=++i;
        const text=n>200?'stop':'make the top '+(n%2?'1.6':'1.4')+' m';
        return Response.json({text,stop:n>200,final:false,rms:0});
      }
      if(url==='/api/model'){
        const id=i;
        if(id%2)await new Promise<void>(resolve=>release=resolve);
        else wait=(async()=>{
          await frame();await frame();
          const before=window.nitroTrace.revision;
          release();
          await frame();await frame();
          frames.push([id,performance.now(),before,window.nitroTrace.revision]);
        })();
        return new Response(JSON.stringify({draft:id%2?old:next,job:id})+'\n');
      }
      return original(url,opts);
    };
  },{old,next});
  await page.goto('/');
  await page.getByText('Continuous',{exact:true}).click();
  await page.getByLabel('Start voice input').click();
  await page.waitForFunction(()=>(window as any).framesLog.length===100,null,{timeout:90000});
  const log:number[][]=await page.evaluate(()=>(window as any).framesLog);
  await fs.writeFile(path.join(process.env.NITRO_REPORT_DIR!,'frame-races.json'),JSON.stringify(log));
  expect(log.filter(([, ,a,b])=>a!==next.scene.revision||b!==next.scene.revision)).toEqual([]);
  expect((await (await page.request.get('/api/scene')).json()).scene).toEqual(state.scene);
});
