import {test,expect} from '@playwright/test';
import fs from 'node:fs/promises';
import path from 'node:path';

if(process.env.NITRO_PACED_REPORT) test('measure an end-of-prompt baseline for each paced recording',async({page})=>{
  test.setTimeout(300000);
  const root=process.env.NITRO_PACED_REPORT!;
  const pairs=[];
  await page.goto('/');
  for(let i=30;i<40;i++){
    const {duration,frame,events}=JSON.parse(await fs.readFile(path.join(root,String(i),'timing.json'),'utf8'));
    const text=events.filter((e:{request?:string})=>e.request).at(-1).request;
    const scene=async()=> (await (await page.request.get('/api/scene')).json()).scene;
    const before=await scene();
    expect(Object.keys(before.objects)).toHaveLength(0);
    await page.getByLabel('Modeling instruction').fill(text);
    const start=Date.now();
    await page.getByRole('button',{name:'Build',exact:true}).click();
    await page.waitForFunction(r=>window.nitroTrace.revision>r||document.querySelector('[role=alert]'),before.revision);
    const first=Date.now()-start;
    await expect(page.getByRole('button',{name:'Build',exact:true})).toBeVisible({timeout:61000});
    const after=await scene();
    const committed=Object.keys(after.objects).length>0;
    pairs.push({i,text,duration,frame,endOnlyFrame:committed?duration+first:null,committed,objects:after.objects,errors:await page.getByRole('alert').allTextContents()});
    await fs.writeFile(path.join(process.env.NITRO_REPORT_DIR!,'pairs.json'),JSON.stringify(pairs,null,2));
    if(committed){
      await page.getByLabel('Undo',{exact:true}).click();
      await expect(page.getByLabel('Undo',{exact:true})).toBeDisabled();
    }
    if(await page.getByLabel('Dismiss message').isVisible())await page.getByLabel('Dismiss message').click();
  }
  expect(pairs.filter(p=>!p.committed).map(p=>p.i)).toEqual([]);
});
