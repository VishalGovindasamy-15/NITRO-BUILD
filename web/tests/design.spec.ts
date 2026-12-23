import { test,expect } from '@playwright/test';
import fs from 'node:fs/promises';
import path from 'node:path';
test('object design without mandatory dimensions or layer names',async({page})=>{
 test.setTimeout(160000);
 await page.goto('/');
 const input=page.getByLabel('Modeling instruction');
 const button=(name:string)=>page.getByRole('button',{name,exact:true});
 const results=[];
 for(const [prompt,label,n] of [
  ['Create a wooden table with four metal legs, two metres long. Actually, make it one and a half metres.','corrected',5],
  ['create a mobile stand','phone',6],
  ['just build table','plain',5],
  ['build a garden lamp','lamp',1]
 ] as const){
   await input.fill(prompt);
   await button('Build').click();
   await expect(input).toHaveValue('',{timeout:75000});
   const {scene}=await page.request.get('/api/scene').then(r=>r.json());
   expect(Object.keys(scene.objects).length).toBeGreaterThanOrEqual(n);
   if(label==='corrected'){
     expect(scene.objects.table_top.geometry.size_mm[0]).toBe(1500);
     expect(Object.values(scene.objects).filter((o:any)=>o.purpose==='Metal leg')).toHaveLength(4);
   }
   if(label==='phone')expect(scene.objects.backrest.geometry.size_mm[2]).toBeGreaterThan(0);
   await expect.poll(()=>page.evaluate(()=>window.nitroTrace.revision)).toBe(scene.revision);
   results.push({prompt,scene});
   await page.screenshot({path:path.join(process.env.NITRO_REPORT_DIR!,label+'.png')});
   await button('Undo').click();
   await expect(button('Add box')).toBeVisible();
 }
 await fs.writeFile(path.join(process.env.NITRO_REPORT_DIR!,'designs.json'),JSON.stringify(results,null,2));
});
