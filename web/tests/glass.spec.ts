import {test,expect} from '@playwright/test';
import path from 'node:path';
test('all-glass table, plural edit and assembly movement',async({page})=>{
  test.setTimeout(100000);
  await page.goto('/');
  const scene=async()=> (await (await page.request.get('/api/scene')).json()).scene.objects;
  const build=async(text:string)=>{
    const input=page.getByLabel('Modeling instruction');
    await input.fill(text);
    await page.getByRole('button',{name:'Build',exact:true}).click();
    await expect(input).toHaveValue('',{timeout:70000});
  };
  await build('create a table full of glass');
  const before=await scene();
  expect(Object.values(before)).toHaveLength(5);
  expect(Object.values(before).every((l:any)=>l.material==='glass')).toBe(true);
  await build('convert all the legs to wood');
  expect(Object.values(await scene()).filter((l:any)=>l.material==='wood')).toHaveLength(4);
  await build('convert all the legs to glass');
  const after=await scene();
  expect(Object.keys(after)).toEqual(Object.keys(before));
  expect(Object.values(after).every((l:any)=>l.material==='glass')).toBe(true);
  await page.getByRole('button',{name:'Layer',exact:true}).click();
  await page.getByLabel('Position X (mm)').fill('450');
  await page.getByText('Apply placement',{exact:true}).click();
  await expect.poll(async()=>(await scene()).table_top.transform[0]).toBe(450);
  expect((await scene()).leg_1.transform[0]).toBe(before.leg_1.transform[0]+450);
  await page.screenshot({path:path.join(process.env.NITRO_REPORT_DIR!,'glass.png')});
});
