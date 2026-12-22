import {test,expect} from '@playwright/test';
for(const width of [1440,360]){
  test('editable assemblies and scrolling '+width,async({page})=>{
    await page.setViewportSize({width,height:width===360?800:900});
    await page.goto('/');
    const button=(name:string)=>page.getByRole('button',{name:new RegExp('^'+name+'$','i')});
    for(const [name,count] of [['robot',17],['pavilion',23],['drive',24]] as const){
      await button(name).click();
      await expect(page.locator('.layer-row')).toHaveCount(count);
      if(width===360)await button('Layers').click();
      const last=page.locator('.layer-row').last();
      await last.click();
      const bounds=await last.boundingBox();
      expect(bounds!.y+bounds!.height).toBeLessThanOrEqual((await page.locator('footer').boundingBox())!.y+1);
      if(width===360)await button('Close layers panel').click();
      await button('Undo').click();
      await expect(button('robot')).toBeVisible();
    }
  });
}
