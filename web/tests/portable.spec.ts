import {test,expect} from '@playwright/test';
import {pathToFileURL} from 'node:url';
import path from 'node:path';
if(process.env.NITRO_PORTABLE)test('offline engine inspection and exploded view',async({page,context})=>{
  await context.setOffline(true);
  const dir=process.env.NITRO_REPORT_DIR!;
  await page.goto(pathToFileURL(process.env.NITRO_PORTABLE!).href);
  await expect(page.locator('#info')).toContainText('44 editable');
  await page.screenshot({path:path.join(dir,'artifact.png')});
  await page.locator('select').selectOption({label:'drive gear'});
  await expect(page.locator('#info')).toContainText('156 × 50 × 156 mm');
  await page.locator('input').fill('75');
  await page.screenshot({path:path.join(dir,'explode.png')});
  await page.getByText('Reset view').click();
  await expect(page.locator('input')).toHaveValue('0');
});
