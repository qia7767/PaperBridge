// Page-owned outlines, native resize gestures and detached settings drag areas.
const assert=require('node:assert/strict'),path=require('node:path');
const {pathToFileURL}=require('node:url'),{chromium}=require('playwright-core'),{prepare}=require('./fixtures/mock-tauri.cjs');
const base=pathToFileURL(path.resolve(__dirname,'../web')+path.sep).href;
(async()=>{
 const browser=await chromium.launch({executablePath:'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',headless:true,ignoreDefaultArgs:['--hide-scrollbars']}),errors=[];
 try{
  for(const mode of ['text','ocr_only','dynamic']){
   const p=await browser.newPage({viewport:{width:907,height:349},deviceScaleFactor:1.25});await prepare(p,'zh',mode);p.on('pageerror',e=>errors.push(String(e)));
   await p.goto(base+'result.html');await p.waitForFunction(()=>!document.documentElement.hasAttribute('data-result-loading'));
   const original=await p.locator('.result-main').boundingBox();assert.deepEqual(original,{x:6,y:6,width:895,height:337});
   for(const edge of ['n','s','w','e','nw','ne','sw','se']){
    const handle=p.locator('.popup-resize-edge[data-edge='+edge+']');assert.equal(await handle.evaluate(e=>getComputedStyle(e).backgroundColor),'rgba(0, 0, 0, 0)');
    await handle.click();assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='result_window_action').at(-1).args.action),'resize:'+edge);
   }
   assert.deepEqual(await p.locator('.result-main').boundingBox(),original,'Resize hit areas do not consume or crop layout pixels');
   for(const shadow of [false,true]){
    await p.evaluate(shadow=>{const styles=PaperBridgePopupStyle.defaults();for(const style of Object.values(styles))style.window_shadow=shadow;emit('result-settings',{result_styles:styles})},shadow);
    const surface=p.locator('.result-main');assert.deepEqual(await surface.boundingBox(),shadow?original:{x:0,y:0,width:907,height:349});
    assert.equal(await surface.evaluate(e=>getComputedStyle(e).borderRadius),'9px');
    assert.equal(await surface.evaluate(e=>getComputedStyle(e).boxShadow==='none'),!shadow);
   }
   await p.click('#window-minimize');assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='result_window_action').at(-1).args.action),'minimize');
   await p.close();
  }
  for(const page of ['windows','providers','shortcuts','dynamic','tools']){
   const p=await browser.newPage({viewport:{width:940,height:680}});await prepare(p,'zh');p.on('pageerror',e=>errors.push(String(e)));await p.goto(base+'settings-'+page+'.html');
   await p.waitForFunction(()=>document.getElementById('settings-dialog').open);
   const heading=await p.locator('.settings-page-heading').boundingBox();assert.ok(heading.y<=17,page+' heading must use the top space');
   const scrollbar=await p.evaluate(()=>{const body=document.querySelector('.settings-body'),close=document.querySelector('[data-window=close]'),r=body.getBoundingClientRect(),c=close.getBoundingClientRect();return{center:r.right-4,closeCenter:c.left+c.width/2,trackTop:r.top+parseFloat(getComputedStyle(body,'::-webkit-scrollbar-track').marginTop),closeBottom:c.bottom,width:getComputedStyle(body,'::-webkit-scrollbar').width}});
   assert.equal(scrollbar.width,'8px');assert.ok(Math.abs(scrollbar.center-scrollbar.closeCenter)<1,page+' scrollbar is centered under Close');assert.ok(scrollbar.trackTop>scrollbar.closeBottom,page+' track begins below the window buttons');
   await p.mouse.click(450,8);assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='settings_window_action').at(-1)?.args.action),'drag',page+' top space must drag');
   await p.mouse.click(450,heading.y+10);assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='settings_window_action').at(-1)?.args.action),'drag');
   const before=await p.evaluate(()=>calls.filter(c=>c.cmd==='settings_window_action'&&c.args.action==='drag').length);
   await p.locator('.manager-window-controls [data-window=minimize]').click();assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='settings_window_action').at(-1).args.action),'minimize');
   assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='settings_window_action'&&c.args.action==='drag').length),before,'Window buttons remain clickable');
   if(page==='windows'){
    await p.mouse.move(scrollbar.center,scrollbar.trackTop+12);await p.mouse.down();await p.mouse.move(scrollbar.center,scrollbar.trackTop+110,{steps:6});await p.mouse.up();assert.ok(await p.locator('.settings-body').evaluate(e=>e.scrollTop>0),'Inset scrollbar can be dragged');await p.locator('.settings-body').evaluate(e=>e.scrollTop=0);
    await p.locator('#toolbar-kind').locator('..').locator('.language-trigger').click();assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='settings_window_action'&&c.args.action==='drag').length),before,'Picker does not start a drag');await p.keyboard.press('Escape');
    await p.locator('.settings-body').evaluate(e=>e.scrollTop=400);await p.evaluate(()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r))));
    const preview=await p.locator('.toolbar-preview-heading').boundingBox();await p.mouse.click(preview.x+180,preview.y+10);
    assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='settings_window_action'&&c.args.action==='drag').length),before+1,'Sticky preview blank heading remains draggable after scrolling');
    assert.ok((await p.locator('.settings-page-heading').boundingBox()).y<0,'Content heading scrolls away');
   }
   await p.close();
  }
  assert.deepEqual(errors,[]);console.log('PASS: page-owned outlines and shadow margins in three popup types; native resize handles; five detached settings windows keep their scrollbar below Close, retain dragging, and scroll through the inset thumb.');
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
