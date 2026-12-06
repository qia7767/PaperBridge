const assert=require('node:assert/strict'),path=require('node:path');
const {pathToFileURL}=require('node:url'),{chromium}=require('playwright-core'),{prepare}=require('./fixtures/mock-tauri.cjs');
const base=pathToFileURL(path.resolve(__dirname,'../web')+path.sep).href;
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.PLAYWRIGHT_BROWSER||'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',headless:true});
 try{
  for(const lang of ['zh','en','zht','ja']){
   const p=await browser.newPage({viewport:{width:1100,height:800}});await prepare(p,lang);await p.addInitScript(()=>cfg.capture_line_color='#3985ff');
   await p.goto(base+'index.html');await p.click('#settings');await p.click('#tab-tools');
   const color=p.locator('#capture-line-color');assert.equal(await color.inputValue(),'#3985ff');await color.click();
   await p.locator('.color-hex').fill('#bb3355');await p.locator('[data-color-action=confirm]').click();
   assert.equal(await p.locator('#capture-line-preview rect').evaluate(e=>getComputedStyle(e).stroke),'rgb(187, 51, 85)');
   await p.click('#settings-save');await p.waitForFunction(()=>cfg.capture_line_color==='#bb3355');
   if(await p.locator('#settings-dialog').isVisible())await p.locator('#settings-close').click();await p.click('#settings');assert.equal(await color.inputValue(),'#bb3355');await p.close();
   const detached=await browser.newPage();await prepare(detached,lang);await detached.addInitScript(()=>{cfg.capture_line_color='#bb3355';const original=__TAURI__.core.invoke;__TAURI__.core.invoke=(cmd,args)=>cmd==='settings_window_view'?Promise.resolve({}):original(cmd,args)});
   await detached.goto(base+'settings-tools.html');await detached.waitForFunction(()=>document.querySelector('#capture-line-color').value==='#bb3355');await detached.close();
  }
  const region=await browser.newPage();await prepare(region,'zh');await region.addInitScript(()=>cfg.capture_line_color='#bb3355');await region.goto(base+'region.html');await region.waitForSelector('#region .capture-edge',{state:'attached'});
  assert.equal(await region.locator('.capture-edge line').first().evaluate(e=>getComputedStyle(e).stroke),'rgb(187, 51, 85)');assert.equal(await region.locator('#region>span').first().evaluate(e=>getComputedStyle(e).borderTopColor),'rgb(187, 51, 85)');
  await region.evaluate(()=>emit('capture-style-changed',{capture_line_color:'#3985ff',capture_line_width:2,capture_line_style:'solid'}));assert.equal(await region.locator('.capture-edge line').first().evaluate(e=>getComputedStyle(e).stroke),'rgb(57, 133, 255)');
  console.log('PASS: four-language color picker, preview, saved/reopened and detached settings, screenshot/live-region outlines and handles.');
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
