import path from 'node:path';
import {test,expect} from '@playwright/test';
test('room is drawn one layer at a time and editable from inside and below',async({page})=>{
  await page.goto('/');
  const input=page.getByLabel('Modeling instruction');
  const build=async(text:string)=>{
    await input.fill(text);
    await page.getByRole('button',{name:'Build',exact:true}).click();
    await expect(input).toHaveValue('',{timeout:30000});
  };
  await page.evaluate(()=>{
    const stages:number[]=[];
    Object.assign(window,{stages});
    function observe(){
      const n=document.querySelectorAll('.layer-row').length;
      if(n!==stages.at(-1))stages.push(n);
      requestAnimationFrame(observe)
    }
    observe();
  });
  await build('Create a 5 x 6 room with windows on two sides and a medium sofa in the corner and a flower vase and glass table near the window');
  const scene=async()=> (await (await page.request.get('/api/scene')).json()).scene;
  const s=await scene();
  const count=Object.keys(s.objects).length;
  expect(count).toBeGreaterThan(15);
  expect(await page.evaluate(()=>(window as any).stages)).toEqual(Array.from({length:count+1},(_,i)=>i));
  expect(s.objects.table_top.material).toBe('glass');
  await page.getByLabel('Camera view').selectOption('cutaway');
  await page.screenshot({path:path.join(process.env.NITRO_REPORT_DIR!,'room.png')});
  await page.getByLabel('Camera view').selectOption('bottom');
  await expect.poll(()=>page.evaluate(()=>window.nitroTrace.camera[1])).toBeLessThan(0);
  await page.getByLabel('Camera view').selectOption('inside');
  await expect.poll(()=>page.evaluate(()=>window.nitroTrace.camera[1])).toBeCloseTo(1.55);
  await page.screenshot({path:path.join(process.env.NITRO_REPORT_DIR!,'inside.png')});
  await page.getByRole('button',{name:/sofa_seat/}).click();
  await build('make the selected layer red leather');
  expect((await scene()).objects.sofa_seat.material).toBe('leather');
  await page.getByLabel('Position X (mm)').fill('100');
  await page.getByRole('button',{name:'Apply placement'}).click();
  await expect.poll(async()=> (await scene()).objects.sofa_seat.transform[0]).toBe(100);
  await page.getByLabel('Surface material').selectOption('glass');
  await page.getByRole('button',{name:'Apply finish'}).click();
  await expect.poll(async()=> (await scene()).objects.sofa_seat.rgba[3]).toBeLessThan(1);
});
