// Page-owned outlines, native resize gestures and detached settings drag areas.
const assert=require('node:assert/strict'),path=require('node:path');
const {pathToFileURL}=require('node:url'),{chromium}=require('playwright-core'),{prepare}=require('./fixtures/mock-tauri.cjs');
const base=pathToFileURL(path.resolve(__dirname,'../web')+path.sep).href;
(async()=>{
 const browser=await chromium.launch({executablePath:'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',headless:true}),errors=[];
 try{
  for(const mode of ['text','ocr_only','dynamic']){
   const p=await browser.newPage({viewport:{width:907,height:349},deviceScaleFactor:1.25});await prepare(p,'zh',mode);p.on('pageerror',e=>errors.push(String(e)));
   await p.goto(base+'result.html');await p.waitForFunction(()=>!document.documentElement.hasAttribute('data-result-loading'));
   const original=await p.locator('.result-main').boundingBox();assert.deepEqual(original,{x:0,y:0,width:907,height:349});
   for(const edge of ['n','s','w','e','nw','ne','sw','se']){
    const handle=p.locator('.popup-resize-edge[data-edge='+edge+']');assert.equal(await handle.evaluate(e=>getComputedStyle(e).backgroundColor),'rgba(0, 0, 0, 0)');
    await handle.click();assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='result_window_action').at(-1).args.action),'resize:'+edge);
   }
   assert.deepEqual(await p.locator('.result-main').boundingBox(),original,'Resize hit areas do not consume or crop layout pixels');
   await p.click('#window-minimize');assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='result_window_action').at(-1).args.action),'minimize');
   await p.close();
  }
  for(const page of ['windows','providers','shortcuts','dynamic','tools']){
   const p=await browser.newPage({viewport:{width:940,height:680}});await prepare(p,'zh');p.on('pageerror',e=>errors.push(String(e)));await p.goto(base+'settings-'+page+'.html');
   await p.waitForFunction(()=>document.getElementById('settings-dialog').open);
   const heading=await p.locator('.settings-page-heading').boundingBox();assert.ok(heading.y<=17,page+' heading must use the top space');
   await p.mouse.click(450,8);assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='settings_window_action').at(-1)?.args.action),'drag',page+' top space must drag');
   await p.mouse.click(450,heading.y+10);assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='settings_window_action').at(-1)?.args.action),'drag');
   const before=await p.evaluate(()=>calls.filter(c=>c.cmd==='settings_window_action'&&c.args.action==='drag').length);
   await p.locator('.manager-window-controls [data-window=minimize]').click();assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='settings_window_action').at(-1).args.action),'minimize');
   assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='settings_window_action'&&c.args.action==='drag').length),before,'Window buttons remain clickable');
   if(page==='windows'){
    await p.locator('#toolbar-kind').locator('..').locator('.language-trigger').click();assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='settings_window_action'&&c.args.action==='drag').length),before,'Picker does not start a drag');await p.keyboard.press('Escape');
    await p.locator('.settings-body').evaluate(e=>e.scrollTop=400);await p.evaluate(()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r))));
    const preview=await p.locator('.toolbar-preview-heading').boundingBox();await p.mouse.click(preview.x+180,preview.y+10);
    assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='settings_window_action'&&c.args.action==='drag').length),before+1,'Sticky preview blank heading remains draggable after scrolling');
    assert.ok((await p.locator('.settings-page-heading').boundingBox()).y<0,'Content heading scrolls away');
   }
   await p.close();
  }
  assert.deepEqual(errors,[]);console.log('PASS: transparent page-edge resize handles in three popup types; complete page bounds; five detached settings windows use top space and retain drag and control behavior after scrolling.');
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
