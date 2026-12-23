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
