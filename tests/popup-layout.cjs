// Page-owned outlines, native resize gestures and detached settings drag areas.
const assert=require('node:assert/strict'),path=require('node:path');
const {pathToFileURL}=require('node:url'),{chromium}=require('playwright-core'),{prepare}=require('./fixtures/mock-tauri.cjs');
const base=pathToFileURL(path.resolve(__dirname,'../web')+path.sep).href;
async function dragAt(page,x,y){await page.mouse.move(x,y);await page.mouse.down();await page.mouse.move(x+12,y+6,{steps:3});await page.mouse.up();}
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
   const p=await browser.newPage({viewport:{width:940,height:680}});await prepare(p,'zh');await p.addInitScript(()=>{cfg.translator_engine='hymt3';cfg.ocr_engine='PaddleOCR-VL-1.8';});p.on('pageerror',e=>errors.push(String(e)));await p.goto(base+'settings-'+page+'.html');
   await p.waitForFunction(()=>document.getElementById('settings-dialog').open);
   const heading=await p.locator('.settings-page-heading').boundingBox();assert.ok(heading.y<=17,page+' heading must use the top space');
   const scrollbar=await p.evaluate(()=>{const body=document.querySelector('.settings-body'),close=document.querySelector('[data-window=close]'),r=body.getBoundingClientRect(),c=close.getBoundingClientRect();return{center:r.right-4,left:r.right-8,edgeGap:innerWidth-r.right,closeRight:c.right,trackTop:r.top+parseFloat(getComputedStyle(body,'::-webkit-scrollbar-track').marginTop),closeBottom:c.bottom,width:getComputedStyle(body,'::-webkit-scrollbar').width}});
   assert.equal(scrollbar.width,'8px');assert.ok(scrollbar.left>=scrollbar.closeRight-1,page+' scrollbar sits to the right of Close');assert.ok(scrollbar.edgeGap>=6&&scrollbar.edgeGap<=12,page+' scrollbar keeps a small inset from the window edge');assert.ok(scrollbar.trackTop>scrollbar.closeBottom,page+' track begins below the window buttons');
   await dragAt(p,450,8);assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='settings_window_action').at(-1)?.args.action),'drag',page+' top space must drag');
   await dragAt(p,450,heading.y+10);assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='settings_window_action').at(-1)?.args.action),'drag');
   const maximizes=await p.evaluate(()=>calls.filter(c=>c.cmd==='settings_window_action'&&c.args.action==='maximize').length);
   await p.mouse.dblclick(600,8);await p.mouse.dblclick(600,8);assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='settings_window_action'&&c.args.action==='maximize').length),maximizes+2,'Top blank space toggles maximize/restore once per double-click');
   const before=await p.evaluate(()=>calls.filter(c=>c.cmd==='settings_window_action'&&c.args.action==='drag').length);
   await p.locator('.manager-window-controls [data-window=minimize]').click();assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='settings_window_action').at(-1).args.action),'minimize');
   assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='settings_window_action'&&c.args.action==='drag').length),before,'Window buttons remain clickable');
   if(page==='windows'){
    await p.mouse.move(scrollbar.center,scrollbar.trackTop+12);await p.mouse.down();await p.mouse.move(scrollbar.center,scrollbar.trackTop+110,{steps:6});await p.mouse.up();assert.ok(await p.locator('.settings-body').evaluate(e=>e.scrollTop>0),'Inset scrollbar can be dragged');await p.locator('.settings-body').evaluate(e=>e.scrollTop=0);
    await p.locator('#toolbar-kind').locator('..').locator('.language-trigger').click();assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='settings_window_action'&&c.args.action==='drag').length),before,'Picker does not start a drag');await p.keyboard.press('Escape');
    await p.locator('.settings-body').evaluate(e=>e.scrollTop=400);await p.evaluate(()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r))));
    const preview=await p.locator('.toolbar-preview-heading').boundingBox();await dragAt(p,preview.x+180,preview.y+10);
    assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='settings_window_action'&&c.args.action==='drag').length),before+1,'Sticky preview blank heading remains draggable after scrolling');
    assert.ok((await p.locator('.settings-page-heading').boundingBox()).y<0,'Content heading scrolls away');
    const previewHost=await p.locator('.toolbar-preview-host').boundingBox(),blank={x:previewHost.x+previewHost.width-12,y:previewHost.y+12};assert.equal(await p.evaluate(({x,y})=>document.elementFromPoint(x,y).className,blank),'toolbar-preview-host');
    await dragAt(p,blank.x,blank.y);assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='settings_window_action'&&c.args.action==='drag').length),before+2,'Unused space beside the sticky preview also drags the window');
    const beforeBlankMax=await p.evaluate(()=>calls.filter(c=>c.cmd==='settings_window_action'&&c.args.action==='maximize').length);await p.mouse.dblclick(blank.x,blank.y);assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='settings_window_action'&&c.args.action==='maximize').length),beforeBlankMax+1,'The same preview blank area supports double-click maximize');
    const text=await p.locator('.style-preview-text').first().boundingBox(),beforePreview=await p.evaluate(()=>calls.filter(c=>c.cmd==='settings_window_action').length);await dragAt(p,text.x+20,text.y+10);await p.mouse.dblclick(text.x+20,text.y+10);assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='settings_window_action').length),beforePreview,'Actual preview content keeps text selection instead of moving/maximizing the settings window');
   }
   await p.setViewportSize({width:940,height:440});await p.locator('.settings-body').evaluate(e=>e.scrollTop=100);await p.evaluate(()=>new Promise(requestAnimationFrame));
   const point=await p.evaluate(()=>{for(const y of [20,8,36])for(const x of [600,450,700,300,200,40,8]){const el=document.elementFromPoint(x,y);if(el?.closest('#settings-dialog')&&!el.closest('button,input,select,textarea,a,label,.language-picker,.language-options,[role=button],[role=combobox],[role=slider],[contenteditable=true]'))return{x,y,target:el.className,legacy:el.matches('#settings-dialog,.settings-body,.setting-section,#toolbar-settings')};}});
   assert.ok(point,page+' retains a usable top blank area after scrolling');if(['providers','tools'].includes(page))assert.equal(point.legacy,false,'Exercise nested form backgrounds that previously stopped dragging');
   const gestures=await p.evaluate(()=>calls.filter(c=>c.cmd==='settings_window_action').length);await p.mouse.click(point.x,point.y);assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='settings_window_action').length),gestures,'Clicking blank space does not prematurely start a native drag');
   await dragAt(p,point.x,point.y);assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='settings_window_action').at(-1)?.args.action),'drag',page+' scrolled nested blank area drags');
   const dragCount=await p.evaluate(()=>calls.filter(c=>c.cmd==='settings_window_action'&&c.args.action==='drag').length),maximizeCount=await p.evaluate(()=>calls.filter(c=>c.cmd==='settings_window_action'&&c.args.action==='maximize').length);
   await p.mouse.dblclick(point.x,point.y);await p.mouse.dblclick(point.x,point.y);assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='settings_window_action'&&c.args.action==='maximize').length),maximizeCount+2,page+' scrolled top blank area maximizes and restores');assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='settings_window_action'&&c.args.action==='drag').length),dragCount,'Double-click does not also start a native drag');
   const field=p.locator('#settings-'+page+' input:enabled:not([type=checkbox]):not([type=color]):not([type=hidden])').filter({visible:true}).first();
   if(await field.count()){
    await field.scrollIntoViewIfNeeded();await field.evaluate(el=>{const body=el.closest('.settings-body');body.scrollTop+=el.getBoundingClientRect().top-body.getBoundingClientRect().top-16;});const beforeField=await p.evaluate(()=>calls.filter(c=>c.cmd==='settings_window_action').length);await field.dblclick();assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='settings_window_action').length),beforeField,'Editing a field does not maximize or drag the window');
   }
   await p.close();
  }
  assert.deepEqual(errors,[]);console.log('PASS: page-owned outlines and shadow margins in three popup types; native resize handles; five detached settings windows keep a right-edge scrollbar beside Close, retain drag/maximize gestures, and scroll through the inset thumb.');
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
