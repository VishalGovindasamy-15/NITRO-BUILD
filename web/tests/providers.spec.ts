import {test,expect} from '@playwright/test';
test('Gemini first and installed local models',async({page})=>{
  await page.goto('/');
  await page.getByLabel('Manage providers').click();
  await expect(page.getByRole('button',{name:'Sign in with Google'})).toBeVisible();
  await page.getByRole('button',{name:'Gemini API',exact:true}).click();
  const dialog=page.getByRole('dialog');
  await expect(dialog.getByLabel('Gemini API key')).toHaveAttribute('type','password');
  await expect(dialog.getByText('Use model')).toBeDisabled();
  await dialog.getByText('Local Ollama').click();
  await dialog.getByText('Load models').click();
  await dialog.getByLabel('Available models').selectOption('qwen2.5:3b',{timeout:8000});
  await dialog.getByText('Use model').click();
  await expect(page.getByLabel('Manage providers')).toContainText('qwen2.5:3b');
});
test('Gemini consent before sending modeling instructions',async({page})=>{
  await page.route('**/api/providers',async route=>{
    if(route.request().postDataJSON().action==='models')return route.fulfill({json:{models:['gemini-test']}});
    await route.continue();
  });
  await page.goto('/');
  await page.getByLabel('Manage providers').click();
  await expect(page.getByRole('button',{name:'Sign in with Google'})).toBeVisible();
  await page.getByRole('button',{name:'Gemini API',exact:true}).click();
  await page.getByLabel('Gemini API key').fill('mock');
  await page.getByText('Load models').click();
  await expect(page.getByLabel('Available models')).toHaveValue('gemini-test');
  await expect(page.getByText('Use model')).toBeDisabled();
  await page.getByRole('checkbox',{name:/Send/}).check();
  await page.getByText('Use model').click();
  await page.route('**/api/model',async route=>{
    await route.fulfill({body:'{"error":"mock end"}\n'});
  });
  await page.getByLabel('Modeling instruction').fill('design a bridge');
  const base_rev=(await (await page.request.get('/api/scene')).json()).scene.revision;
  const req=page.waitForRequest('**/api/model');
  await page.getByRole('button',{name:'Build',exact:true}).click();
  expect((await req).postDataJSON()).toEqual({request:'design a bridge',provider:'google',model:'gemini-test',consent:true,base_rev,draft:false});
});
test('Google preset must be listed, keys clear on error, narrow screens fit',async({page})=>{
  await page.setViewportSize({width:360,height:740});
  let attempts=0;
  await page.route('**/api/providers',async r=>{
    if(r.request().postDataJSON().action!=='models')return r.continue();
    if(++attempts===1)return r.fulfill({status:400,json:{error:'Connection refused'}});
    return r.fulfill({json:{models:['gemini-test','gemini-3.8-flash']}});
  });
  await page.goto('/');
  await page.getByLabel('Manage providers').click();
  await expect(page.getByRole('button',{name:'Sign in with Google'})).toBeVisible();
  await page.getByRole('button',{name:'Gemini API',exact:true}).click();
  const key=page.getByLabel('Gemini API key');
  await key.fill('invalid-fixture');
  await page.getByText('Load models').click();
  await expect(page.getByRole('alert')).toContainText('Connection refused');
  await expect(key).toHaveValue('');
  await key.fill('another-fixture');
  await page.getByText('Load models').click();
  await expect(page.getByLabel('Available models')).toHaveValue('gemini-3.8-flash');
  const dialog=page.getByRole('dialog');
  expect(await dialog.evaluate(e=>e.scrollWidth<=e.clientWidth)).toBeTruthy();
  await dialog.getByRole('button',{name:'Disconnect',exact:true}).click();
  await expect(key).toHaveValue('');
});
test('profile switch clears selection and local logout needs confirmation',async({page})=>{
  const calls:string[]=[];
  const profiles={current:'default',names:{default:'Personal',abc:'Studio'}};
  await page.route('**/api/providers',async route=>{
    const r=route.request().postDataJSON();
    calls.push(r.action);
    if(r.action==='switch')profiles.current=r.account;
    return route.fulfill({json:{providers:[{id:'antigravity',name:'Gemini plan'}],profiles,antigravity:false}});
  });
  await page.goto('/');
  await page.getByLabel('Manage providers').click();
  await page.getByLabel('Google profile').selectOption('abc');
  await expect(page.getByLabel('Google profile')).toHaveValue('abc');
  await page.getByRole('button',{name:'Log out locally'}).click();
  expect(calls).not.toContain('logout');
  await page.getByRole('button',{name:'Confirm logout'}).click();
  await expect.poll(()=>calls.includes('logout')).toBeTruthy();
});
