import {test,expect} from '@playwright/test';
test('live speech draft stays separate until acceptance and supports undo',async({page,context})=>{
  await context.grantPermissions(['microphone']);
  await page.goto('/');
  await page.getByText('Continuous',{exact:true}).click();
  await page.getByLabel('Start voice input').click();
  const scene=async()=> (await (await page.request.get('/api/scene')).json()).scene;
  const accept=page.getByRole('button',{name:'Accept',exact:true});
  await expect(accept).toBeEnabled({timeout:42000});
  expect((await scene()).revision).toBe(0);
  await expect(page.getByLabel('Finish voice input')).toBeVisible();
  await accept.click();
  await expect.poll(async()=>Object.keys((await scene()).objects).length).toBe(5);
  await page.getByLabel('Undo',{exact:true}).click();
  await expect.poll(async()=>Object.keys((await scene()).objects).length).toBe(0);
});
test('cancel closes capture and leaves committed geometry unchanged',async({page,context})=>{
  await context.grantPermissions(['microphone']);
  await page.goto('/');
  const read=async()=> (await (await page.request.get('/api/scene')).json()).scene;
  const before=await read();
  await page.getByText('Continuous',{exact:true}).click();
  await page.getByLabel('Start voice input').click();
  await page.getByRole('button',{name:'Cancel',exact:true}).click({timeout:20000});
  await expect(page.getByLabel('Start voice input')).toBeEnabled();
  await expect(page.getByRole('button',{name:'Build',exact:true})).toBeVisible();
  expect(await read()).toEqual(before);
});

test('stop during an in-flight room build freezes the displayed layers',async({page,context})=>{
  await context.grantPermissions(['microphone']);
  await page.route('**/api/audio/**',r=>r.fulfill({json:{rms:.05,text:'create a 5 x 6 room with windows on two sides, a sofa and a table and a flower vase',stop:false,final:false}}));
  await page.goto('/');
  await page.getByText('Continuous',{exact:true}).click();
  await page.getByLabel('Start voice input').click();
  await page.locator('.live-stage').waitFor();
  await page.getByRole('button',{name:'Stop',exact:true}).click();
  await expect(page.getByRole('alert')).toContainText('frozen');
  const n=await page.locator('.layer-row').count();
  expect(n).toBeGreaterThan(0);
  expect(n).toBeLessThan(32);
  await page.getByRole('button',{name:'Dismiss message'}).click();
  await page.getByRole('button',{name:'Accept',exact:true}).click();
  await expect.poll(async()=>Object.keys((await (await page.request.get('/api/scene')).json()).scene.objects).length).toBe(n);
  await page.getByLabel('Undo',{exact:true}).click();
  await expect(page.locator('.layer-row')).toHaveCount(0);
});
