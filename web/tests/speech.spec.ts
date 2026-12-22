import {test,expect} from '@playwright/test';
test('synthetic microphone streams a draft with no geometry commit',async({page,context})=>{
 await context.grantPermissions(['microphone']);
 await page.goto('/');
 await page.getByRole('button',{name:'Start voice input'}).click();
 await expect(page.getByRole('button',{name:'Finish voice input'})).toBeVisible();
 await expect(page.getByLabel('Modeling instruction')).not.toHaveValue('',{timeout:18000});
 await expect(page.getByRole('button',{name:'Start voice input'})).toBeVisible({timeout:18000});
 expect((await page.request.get('/api/scene').then(r=>r.json())).scene.revision).toBe(0);
 await expect(page.getByRole('alert')).toContainText('Review');
});
test('permission refusal preserves typed input',async({page})=>{
 await page.addInitScript(()=>{navigator.mediaDevices.getUserMedia=async()=>{throw new DOMException('Denied','NotAllowedError')}});
 await page.goto('/');
 await page.getByRole('button',{name:'Start voice input'}).click();
 await expect(page.getByRole('button',{name:'Voice input unavailable'})).toBeVisible();
 await expect(page.getByLabel('Modeling instruction')).toBeEnabled();
});
test('input loss ends capture and allows typing',async({page,context})=>{
 await context.grantPermissions(['microphone']);
 await page.addInitScript(()=>{
   const original=navigator.mediaDevices.getUserMedia.bind(navigator.mediaDevices);
   navigator.mediaDevices.getUserMedia=async options=>{
     const stream=await original(options);(window as any).track=stream.getAudioTracks()[0];return stream;
   };
 });
 await page.goto('/');
 await page.getByRole('button',{name:'Start voice input'}).click();
 await expect(page.getByRole('button',{name:'Finish voice input'})).toBeVisible();
 await page.evaluate(()=>(window as any).track.dispatchEvent(new Event('ended')));
 await expect(page.getByRole('alert')).toContainText('disconnected');
 await expect(page.getByLabel('Modeling instruction')).toBeEnabled();
});
