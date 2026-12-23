import {test,expect} from '@playwright/test';
import fs from 'node:fs/promises';
import path from 'node:path';
test('local geometry timeline, model output, export, history and clear',async({page})=>{
  test.setTimeout(115000);
  const errors:string[]=[];
  page.on('pageerror',e=>errors.push(e.message));
  await page.goto('/');
  const button=(name:string)=>page.getByRole('button',{name,exact:true});
  const log=page.getByRole('region',{name:'Generation activity'});
  const submit=async(text:string)=>{
    await page.getByLabel('Modeling instruction').fill(text);
    await button('Build').click();
  };
  await button('Generation log').click();
  await submit('create a steam engine with gears');
  await expect(log.getByText('Rendered',{exact:true})).toBeVisible({timeout:25000});
  await expect(log).toContainText('No model call');
  await expect(log).toContainText('Added drive_gear');
  await page.keyboard.press('Escape');
  await button('Undo').click();
  await expect(button('Add box')).toBeVisible();
  await button('Generation log').click();
  await submit('create a mobile stand');
  await expect(log.locator('pre')).toContainText('stand',{timeout:65000});
  await expect(log.getByText('Rendered',{exact:true})).toBeVisible({timeout:15000});
  await page.screenshot({path:path.join(process.env.NITRO_REPORT_DIR!,'log.png')});
  await button('History · 2').click();
  await log.getByText('create a steam engine with gears',{exact:true}).click();
  await expect(log).toContainText('Added drive_gear');
  const saved=page.waitForEvent('download');
  await button('Save JSON').click();
  const file=path.join(process.env.NITRO_REPORT_DIR!,'activity.json');
  await (await saved).saveAs(file);
  const [model,local]=JSON.parse(await fs.readFile(file,'utf8'));
  expect(model.output).toContain('stand');
  expect(model.streamMs).toBeGreaterThanOrEqual(model.firstMs);
  expect(model.final).toBeGreaterThanOrEqual(model.received);
  expect(model.stages.length).toBeGreaterThan(0);
  expect(local.providerUsed).toBe(false);
  expect(local.final).toBeGreaterThan(local.preview);
  await page.setViewportSize({width:360,height:800});
  await button('Clear').click();
  await expect(log).toContainText('Submit a modeling request');
  await button('Close generation log').click();
  await expect(button('Generation log')).toBeInViewport();
  expect(errors).toEqual([]);
});
test('partial model response appears before completion and a failure stays in the log',async({page})=>{
  await page.addInitScript(()=>{
    const fetch=window.fetch;
    window.fetch=async(url,init)=>{
      if(url!=='/api/model')return fetch(url,init);
      return new Response(new ReadableStream({
        start(c){
          const send=(v:unknown)=>c.enqueue(new TextEncoder().encode(JSON.stringify(v)+'\n'));
          send({activity:{kind:'start'}});
          send({activity:{kind:'text',delta:'["unfinished',firstMs:12}});
          Object.assign(window,{endModel:()=>{send({error:'Invalid part record'});c.close()}});
        }
      }));
    };
  });
  await page.setViewportSize({width:360,height:800});
  await page.goto('/');
  await page.getByRole('button',{name:'Generation log'}).click();
  await page.getByLabel('Modeling instruction').fill('build a test assembly');
  await page.getByRole('button',{name:'Build',exact:true}).click({timeout:4000});
  const log=page.getByRole('region',{name:'Generation activity'});
  await expect(log.locator('pre')).toContainText('unfinished');
  await expect(log).toContainText('Generating');
  await page.evaluate(()=>(window as any).endModel());
  await expect(log).toContainText('Invalid part record');
  await expect(log).toContainText('Failed');
});
