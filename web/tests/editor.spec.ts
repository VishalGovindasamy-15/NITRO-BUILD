import path from 'node:path';
import fs from 'node:fs/promises';
import { test,expect } from '@playwright/test';
test('blank scene to editable sensor assembly',async({page})=>{
 await page.goto('/');
 await page.getByRole('button',{name:'Add cylinder'}).click();
 await expect(page.getByRole('heading',{name:'cylinder1'})).toBeVisible();
 await page.getByLabel('Length (mm)').fill('750');
 await page.getByRole('button',{name:'Apply dimensions'}).click();
 await expect.poll(()=>page.evaluate(()=>window.nitroTrace.revision)).toBe(5);
 await page.getByLabel('Add shape').selectOption('ellipsoid');
 await expect(page.getByRole('heading',{name:'ellipsoid2'})).toBeVisible();
 const {scene,meshes}=await page.request.get('/api/scene').then(r=>r.json());
 expect(scene.objects.cylinder1.geometry.size_mm).toEqual([750,600,600]);
 expect(scene.objects.ellipsoid2.transform[2]).toEqual(900);
 expect(Object.keys(meshes)).toHaveLength(2);
 await page.getByRole('button',{name:'Undo',exact:true}).click();
 await expect(page.getByRole('heading',{name:'cylinder1'})).toBeVisible();
});
for(const viewport of [{width:1440,height:900},{width:360,height:800}]){
 test(`table editing ${viewport.width}`,async({page})=>{
  await page.setViewportSize(viewport);const errors:string[]=[];page.on('pageerror',e=>errors.push(e.message));
  await page.goto('/');await page.getByRole('button',{name:'Create table',exact:true}).first().click();
  await expect.poll(()=>page.evaluate(()=>window.nitroTrace?.revision||0)).toBeGreaterThan(0);
  if(viewport.width<600)await page.getByRole('button',{name:'Layers',exact:true}).click();
  await page.getByRole('button',{name:/Support 1/}).click();
  if(viewport.width<600)await page.getByRole('button',{name:'Properties',exact:true}).click();
  await expect(page.getByLabel('Length (mm)')).toHaveValue('60');
  if(viewport.width<600)await page.getByRole('button',{name:'Layers',exact:true}).click();
  await page.getByRole('button',{name:/Tabletop/}).click();
  if(viewport.width<600)await page.getByRole('button',{name:'Properties',exact:true}).click();
  const revision=await page.evaluate(()=>window.nitroTrace.revision);
  await page.getByLabel('Length (mm)').fill('1400');await page.getByRole('button',{name:'Apply dimensions',exact:true}).click();
  await expect.poll(()=>page.evaluate(()=>window.nitroTrace.revision)).toBe(revision+3);
  await expect(page.getByLabel('Length (mm)')).toHaveValue('1400');
  const scene=await page.request.get('/api/scene').then(r=>r.json());expect(scene.scene.objects.leg0.transform[0]).toBe(-620);await fs.writeFile(path.join(process.env.NITRO_REPORT_DIR!,`scene-${viewport.width}.json`),JSON.stringify(scene));
  await page.getByRole('button',{name:'Undo',exact:true}).click();await expect(page.getByLabel('Length (mm)')).toHaveValue('1600');
  await expect(page.getByRole('button',{name:'Voice input unavailable',exact:true})).toBeVisible();
  for(const name of ['Create table','Undo']) {const box=await page.getByRole('button',{name,exact:true}).first().boundingBox();expect(box).not.toBeNull();expect(box!.x).toBeGreaterThanOrEqual(0);expect(box!.x+box!.width).toBeLessThanOrEqual(viewport.width);}
  await page.screenshot({path:path.join(process.env.NITRO_REPORT_DIR!,`editor-${viewport.width}.png`),fullPage:true});if(viewport.width<600){await page.getByRole('button',{name:'Close properties panel',exact:true}).click();await expect(page.getByLabel('Length (mm)')).not.toBeVisible();await page.screenshot({path:path.join(process.env.NITRO_REPORT_DIR!,`viewport-${viewport.width}.png`)});const before=await page.evaluate(()=>window.nitroTrace.target);const client=await page.context().newCDPSession(page);await client.send('Input.dispatchTouchEvent',{type:'touchStart',touchPoints:[{x:120,y:260},{x:220,y:260}]});await client.send('Input.dispatchTouchEvent',{type:'touchMove',touchPoints:[{x:140,y:280},{x:240,y:280}]});await client.send('Input.dispatchTouchEvent',{type:'touchEnd',touchPoints:[]});await expect.poll(()=>page.evaluate(()=>window.nitroTrace.target)).not.toEqual(before);}
  expect(errors).toEqual([]);
 });
}

test('script, keyboard undo, frame latency and geometry disposal',async({page})=>{
 await page.setViewportSize({width:1440,height:900});const errors:string[]=[];page.on('pageerror',e=>errors.push(e.message));await page.goto('/');await page.getByRole('button',{name:'Create table',exact:true}).first().click();await expect.poll(()=>page.evaluate(()=>window.nitroTrace.revision)).toBeGreaterThan(0);
 await page.getByRole('button',{name:'Script',exact:true}).click();const recipe=JSON.parse(await page.getByLabel('Modeling recipe').inputValue());recipe.op.value=1400;await page.getByLabel('Modeling recipe').fill(JSON.stringify(recipe));await page.getByRole('button',{name:'Apply recipe',exact:true}).click();await expect.poll(()=>page.evaluate(()=>window.nitroTrace.revision)).toBe(recipe.base_rev+1);
 await page.getByRole('button',{name:'Properties',exact:true}).click();await expect(page.getByLabel('Length (mm)')).toHaveValue('1400');await page.keyboard.press('Control+z');await expect(page.getByLabel('Length (mm)')).toHaveValue('1600');
 await expect.poll(()=>page.evaluate(()=>window.nitroTrace.edits.length)).toBeGreaterThan(0);await page.evaluate(()=>new Promise<void>(resolve=>requestAnimationFrame(()=>requestAnimationFrame(()=>resolve()))));await page.evaluate(()=>window.nitroTrace.edits=[]);
 for(let i=0;i<30;i++){const revision=await page.evaluate(()=>window.nitroTrace.revision);await page.getByLabel('Length (mm)').fill(String(1400+i));await page.getByRole('button',{name:'Apply dimensions',exact:true}).click();await expect.poll(()=>page.evaluate(()=>window.nitroTrace.revision)).toBe(revision+3);await expect.poll(()=>page.evaluate(()=>window.nitroTrace.edits.length)).toBeGreaterThanOrEqual(i+1);}
 const trace=await page.evaluate(()=>window.nitroTrace);const timings=trace.edits.slice(-30).sort((a,b)=>a-b);expect(timings.length).toBe(30);expect(timings[28]).toBeLessThan(200);expect(trace.geometryCount).toBeLessThanOrEqual(8);expect(errors).toEqual([]);await fs.writeFile(path.join(process.env.NITRO_REPORT_DIR!,'frame-trace.json'),JSON.stringify({p95_ms:timings[28],trace,renderer:'Chrome SwiftShader; frame samples are observed, not physical-device certification'},null,2));
});
