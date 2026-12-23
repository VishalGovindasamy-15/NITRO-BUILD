const {chromium}=require('../web/node_modules/playwright');
(async()=>{
const browser=await chromium.launchPersistentContext('.build/edge-profile',{ignoreDefaultArgs:['--disable-component-update'],chromiumSandbox:true,executablePath:process.cwd()+'/.cache/edge-dev/opt/microsoft/msedge-dev/msedge',headless:true,args:['--use-fake-device-for-media-stream','--use-file-for-fake-audio-capture='+process.cwd()+'/reports/M14/revision/request0.wav%noloop','--disable-sync']});
try{
const page=await browser.newPage();
await browser.grantPermissions(['microphone'],{origin:'http://127.0.0.1:3226'});
await page.goto('http://127.0.0.1:3226');
await page.getByLabel('Voice engine').selectOption('edge');
await page.waitForTimeout(2000); await browser.setOffline(true);console.log(await page.evaluate(()=>(window.SpeechRecognition||window.webkitSpeechRecognition).available({langs:['en-US'],processLocally:true})));
await page.getByLabel('Start voice input').click();
await page.waitForTimeout(12000);
console.log(await page.getByLabel('Modeling instruction').inputValue(),await page.getByRole('alert').allTextContents());
if(!/wooden table/i.test(await page.getByLabel('Modeling instruction').inputValue()))throw Error('No offline table recognition');
}finally{await browser.close()}
})();
