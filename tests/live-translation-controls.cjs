// Toolbar layout reparents controls: their icons must paint without the old container.
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const {pathToFileURL}=require('node:url'),{chromium}=require('playwright-core');
const {prepare}=require('./fixtures/mock-tauri.cjs');
const base=pathToFileURL(path.resolve(__dirname,'../web/result.html')).href;
const output=path.resolve(__dirname,'../test-results');fs.mkdirSync(output,{recursive:true});
async function painted(page,id){
 const result=await page.locator(id+' svg path').evaluate(el=>{const s=getComputedStyle(el),r=el.getBoundingClientRect();return{stroke:s.stroke,width:parseFloat(s.strokeWidth),opacity:Number(s.strokeOpacity),w:r.width,h:r.height}});
 assert.notEqual(result.stroke,'none',id+' lost its stroke after toolbar layout');
 assert.ok(result.width>0&&result.opacity>0&&result.w>0&&result.h>0,JSON.stringify(result));
}
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.PLAYWRIGHT_BROWSER||'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',headless:true}),errors=[];
 try{
  for(const lang of ['zh','en','zht','ja'])for(const theme of ['light','dark']){
   const p=await browser.newPage({viewport:{width:950,height:480}});p.on('pageerror',e=>errors.push(String(e)));await prepare(p,lang,'dynamic');
   await p.addInitScript(({theme})=>{
    cfg.theme=theme;let state={id:job.id,paused:true,interval:2000,region_visible:false};const previous=__TAURI__.core.invoke;
    __TAURI__.core.invoke=async(cmd,args)=>{
     if(cmd==='dynamic_state')return structuredClone(state);
     if(cmd==='dynamic_control'){
      calls.push({cmd,args});if(args.action==='resume')state.paused=false;if(args.action==='pause')state.paused=true;
      if(args.action==='region'){await new Promise(r=>setTimeout(r,180));state.region_visible=!state.region_visible;}
      emit('dynamic-state',structuredClone(state));return structuredClone(state);
     }
     return previous(cmd,args);
    };
   },{theme});
   await p.goto(base);await p.waitForSelector('body[data-result-mode=dynamic]');
   await p.waitForFunction(()=>document.querySelector('#dynamic-pause').closest('.toolbar-flow'));
   for(const width of [420,714,950]){
    await p.setViewportSize({width,height:480});
    const sourceCopy=await p.locator('#copy-source').boundingBox(),targetCopy=await p.locator('#copy-result').boundingBox(),sourceCard=await p.locator('#source-card').boundingBox(),targetCard=await p.locator('.translated-card').boundingBox();
    const sourceInset=sourceCard.x+sourceCard.width-sourceCopy.x-sourceCopy.width,targetInset=targetCard.x+targetCard.width-targetCopy.x-targetCopy.width;
    assert.ok(Math.abs(sourceInset-targetInset)<1,'Live source Copy must align with the trailing edge like target Copy at '+width+'px');
    assert.ok(sourceCopy.x>=sourceCard.x&&sourceInset>=0,'Live source Copy stays inside its panel');
   }
   assert.equal(await p.locator('#dynamic-pause').getAttribute('aria-pressed'),'false');await painted(p,'#dynamic-pause');await painted(p,'#dynamic-region');
   await p.click('#dynamic-pause');await p.waitForFunction(()=>document.querySelector('#dynamic-pause').getAttribute('aria-pressed')==='true');
   assert.equal(await p.locator('#dynamic-pause svg path').getAttribute('d'),'M8 5v14M16 5v14');await painted(p,'#dynamic-pause');
   await p.screenshot({path:path.join(output,'live-running-'+lang+'-'+theme+'.png')});
   const idleRegion=await p.locator('#dynamic-region').evaluate(el=>getComputedStyle(el).boxShadow);
   await p.click('#dynamic-region');await p.waitForFunction(()=>document.querySelector('#dynamic-region').getAttribute('aria-pressed')==='true');await painted(p,'#dynamic-region');
   assert.notEqual(await p.locator('#dynamic-region').evaluate(el=>getComputedStyle(el).boxShadow),idleRegion,'Pressed region button needs persistent visual feedback');
   await p.waitForFunction(()=>!document.querySelector('#dynamic-region').disabled);
   // Custom order / alignment invokes the same reparenting path as real saved profiles.
   await p.evaluate(()=>{const rows=PaperBridgeToolbar.defaults(),r=rows.dynamic.find(r=>r.id==='auto');r.align='right';emit('result-settings',{result_toolbar:rows})});
   await painted(p,'#dynamic-pause');assert.equal(await p.locator('#dynamic-pause svg path').getAttribute('d'),'M8 5v14M16 5v14');
   await p.click('#dynamic-pause');await p.waitForFunction(()=>document.querySelector('#dynamic-pause').getAttribute('aria-pressed')==='false');
   assert.equal(await p.locator('#dynamic-pause svg path').getAttribute('d'),'m8 5 11 7-11 7z');await painted(p,'#dynamic-pause');
   const actions=await p.evaluate(()=>calls.filter(c=>c.cmd==='dynamic_control').length);
   await p.keyboard.press('Control+Alt+Enter');
   assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='dynamic_control').length),actions,'Global shortcut must not double-fire as a local shortcut');
   await p.keyboard.press('Control+Enter');await p.waitForFunction(n=>calls.filter(c=>c.cmd==='dynamic_control'&&c.args.action==='translate').length>n,0);
   assert.equal(await p.locator('#retranslate').getAttribute('title'),await p.evaluate(()=>PaperBridgeI18n.t('立即翻译（Ctrl+Enter）')));
   await p.close();
  }
  for(const lang of ['zh','en','zht','ja']){
   const p=await browser.newPage({viewport:{width:1080,height:760}});p.on('pageerror',e=>errors.push(String(e)));await prepare(p,lang);await p.goto(base.replace('result.html','index.html'));await p.click('#settings');await p.click('#tab-dynamic');
   assert.equal(await p.locator('#key-dynamic-refresh-setting').inputValue(),'Ctrl+Alt+Enter');
   const scope=p.locator('#dynamic-capture-scope').locator('..');await scope.locator('.language-trigger').click();await scope.locator('[data-value="all"]').click();await p.locator('#reuse-dynamic-window').uncheck();
   await p.locator('#key-dynamic-refresh-setting').press('Control+Alt+J');await p.click('#settings-save');
   const saved=await p.evaluate(()=>calls.findLast(c=>c.cmd==='save_settings').args.values);assert.equal(saved.dynamic_capture_hotkey,'Ctrl+Alt+J');assert.equal(saved.dynamic_capture_scope,'all');assert.equal(saved.reuse_dynamic_window,false);assert.equal(saved.dynamic_refresh_shortcut,undefined);
   await p.screenshot({path:path.join(output,'live-settings-'+lang+'.png')});await p.click('#tab-shortcuts');assert.equal(await p.locator('.local-shortcut-heading+div kbd').textContent(),'Ctrl+Enter');assert.equal(await p.locator('.local-shortcut-heading+div input').count(),0);assert.equal(await p.locator('#key-dynamic-refresh').inputValue(),'Ctrl+Alt+J');await p.close();
  }
  assert.deepEqual(errors,[]);console.log('PASS: real button clicks switch play/pause with visible strokes after toolbar reparenting, including region controls, reordered profiles, all four languages and light/dark themes.');
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exit(1)});
