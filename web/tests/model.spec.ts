import {test,expect} from '@playwright/test';
import path from 'node:path';
import fs from 'node:fs/promises';

test('Ollama streams a real two-part assembly and commits one undo group',async({page})=>{
 test.setTimeout(95000);
 await page.goto('/');
 const input=page.getByLabel('Modeling instruction');
 await input.fill('Add box pad 40 by 30 by 2 mm and cylinder key diameter 8 height 6 mm centered at (0,0,4) mm.');
 const submit=page.getByRole('button',{name:'Build',exact:true});
 await expect(submit).toBeEnabled();
 await page.evaluate(()=>{
   const clock={start:0,preview:0,finished:0};
   Object.assign(window,{modelClock:clock});
   document.querySelector('.model-bar')!.addEventListener('submit',()=>clock.start=performance.now(),true);
   const observe=()=>{
     if(clock.start&&window.nitroTrace.revision>0&&!clock.preview)clock.preview=performance.now()-clock.start;
     if(clock.preview&&!document.querySelector('.model-bar [role="status"]'))clock.finished=performance.now()-clock.start;
     else requestAnimationFrame(observe);
   };requestAnimationFrame(observe);
 });
 await submit.click();
 await expect(page.getByRole('status')).toContainText('Preview',{timeout:70000});
 await expect(input).toHaveValue('',{timeout:20000});
 await expect.poll(()=>page.evaluate(()=>window.nitroTrace.revision)).toBe(3);
 const data=await page.request.get('/api/scene').then(r=>r.json());
 expect(data.scene.objects.key.transform).toEqual([0,0,4]);
 expect(data.scene.objects.pad.transform).toEqual([0,0,0]);
 const clock=await page.evaluate(()=>(window as any).modelClock);
 await fs.writeFile(path.join(process.env.NITRO_REPORT_DIR!,'model-clock.json'),JSON.stringify(clock));
 expect(clock.preview).toBeGreaterThan(0);expect(clock.preview).toBeLessThan(clock.finished);
 await page.getByRole('button',{name:'Undo',exact:true}).click();
 await expect(page.getByRole('button',{name:'Add box',exact:true})).toBeVisible();
 await input.fill('Make cylinder motor diameter 40 height 100 mm and cylinder cap diameter 50 height 10 mm.');
 await submit.click();await page.getByRole('button',{name:'Stop',exact:true}).click();
 await expect(page.getByRole('alert')).toContainText('Stopped');
 await expect.poll(async()=>Object.keys((await page.request.get('/api/scene').then(r=>r.json())).scene.objects)).toEqual([]);
});
