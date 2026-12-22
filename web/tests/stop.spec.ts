import {test,expect} from '@playwright/test';
test('spoken stop cancels capture without modifying the scene',async({page,context})=>{
 await context.grantPermissions(['microphone']);
 await page.goto('/');
 await page.getByLabel('Modeling instruction').fill('Keep this draft');
 await page.getByRole('button',{name:'Start voice input'}).click();
 await expect(page.getByRole('alert')).toContainText('Stopped by voice',{timeout:12000});
 await expect(page.getByLabel('Modeling instruction')).toHaveValue('Keep this draft');
 expect((await page.request.get('/api/scene').then(r=>r.json())).scene.revision).toBe(0);
});
