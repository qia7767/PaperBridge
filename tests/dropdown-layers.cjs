// Check actual hit targets, not only CSS z-index values, in short windows.
const assert=require('node:assert/strict'),path=require('node:path');
const {pathToFileURL}=require('node:url'),{chromium}=require('playwright-core'),{prepare}=require('./fixtures/mock-tauri.cjs');
const base=pathToFileURL(path.resolve(__dirname,'../web')+path.sep).href;
let checked=0,flipped=0;
async function audit(page,label){
 const modal=page.locator('dialog:modal').last(),scope=await modal.count()?modal:page.locator('body');
 const triggers=scope.locator('.language-picker>.language-trigger,.font-combobox>.font-toggle');
 for(let i=0;i<await triggers.count();i++){
  const trigger=triggers.nth(i);if(!await trigger.isVisible()||!await trigger.isEnabled())continue;
  await trigger.scrollIntoViewIfNeeded();await trigger.click();
  const menu=page.locator('.language-options:not([hidden])');assert.equal(await menu.count(),1,label+' opens one menu');
  const state=await menu.evaluate(list=>{const r=list.getBoundingClientRect();return{top:r.top,bottom:r.bottom,left:r.left,right:r.right,height:innerHeight,width:innerWidth,popover:list.matches(':popover-open'),up:list.style.top==='auto'}});
  assert.ok(state.popover,label+' uses the shared floating layer');assert.ok(state.left>=0&&state.right<=state.width&&state.top>=0&&state.bottom<=state.height,JSON.stringify({label,state}));
  for(const bottom of [false,true]){
   if(bottom){await menu.evaluate(list=>list.scrollTop=list.scrollHeight);await page.evaluate(()=>new Promise(requestAnimationFrame));}
   const covered=await menu.evaluate(list=>{const r=list.getBoundingClientRect(),bad=[];for(const item of list.querySelectorAll('[role=option]')){const b=item.getBoundingClientRect();for(const y of [b.top+3,b.top+b.height/2,b.bottom-3]){if(y<r.top+4||y>r.bottom-4)continue;const top=document.elementFromPoint(b.left+b.width/2,y);if(!item.contains(top))bad.push({text:item.textContent,cover:top?.className});}}return bad;});
   assert.deepEqual(covered,[],label+' has no covered menu options');
  }
  if(state.up)flipped++;checked++;await page.keyboard.press('Escape');assert.equal(await menu.count(),0,label+' closes with Escape');
 }
}
async function setup(page,theme){
 await prepare(page,'zh');await page.addInitScript(theme=>{
  cfg.theme=theme;cfg.translator_engine='hymt3';cfg.ocr_engine='PaddleOCR-VL-1.8';
  const old=__TAURI__.core.invoke;
  const info=engine=>({engine,models:[{id:engine==='paddleocr'?'gguf-bf16':'small',name:engine+' model',format:'GGUF',installed:true,available:true}],devices:[{id:'cpu',name:'CPU'},{id:'Vulkan0',name:'NVIDIA test GPU'}],selected_model:engine==='paddleocr'?'gguf-bf16':'small',selected_device:'cpu',cpu_threads:0});
  __TAURI__.core.invoke=async(cmd,args)=>{
   if(cmd==='hymt_options')return info(args?.engine||'hymt');if(cmd==='paddleocr_options')return info('paddleocr');
   if(cmd==='model_inventory')return{...await old(cmd,args),hymt_info:info('hymt'),hymt3_info:info('hymt3'),paddleocr_info:info('paddleocr')};
   return old(cmd,args);
  };
 },theme);
}
(async()=>{const browser=await chromium.launch({executablePath:'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',headless:true}),errors=[];try{
 for(const theme of ['light','dark']){
  const p=await browser.newPage({viewport:{width:970,height:435}});p.on('pageerror',e=>errors.push(String(e)));await setup(p,theme);await p.goto(base+'index.html');await p.click('#settings');
  for(const tab of ['general','providers','models','dynamic','terms','windows','tools']){
   const button=p.locator('#tab-'+tab);if(!await button.count())continue;await button.click();await audit(p,theme+'/'+tab);
  }
  await p.click('#tab-general');await p.locator('#ocr-source').locator('..').locator('.language-trigger').click();await p.evaluate(()=>document.getElementById('settings-dialog').close());assert.equal(await p.locator('.language-options:popover-open').count(),0,'Closing a settings dialog also dismisses its floating menu');
  await p.close();
  for(const file of ['settings-providers','settings-dynamic','settings-tools','settings-windows','settings-shortcuts','models','terms','documents']){
   const w=await browser.newPage({viewport:{width:970,height:440}});w.on('pageerror',e=>errors.push(String(e)));await setup(w,theme);await w.goto(base+file+'.html');
   if(file.startsWith('settings-'))await w.waitForSelector('#settings-dialog[open]');else await w.waitForTimeout(80);
   await audit(w,theme+'/'+file);await w.close();
  }
  for(const mode of ['text','ocr_only','dynamic']){
   const w=await browser.newPage({viewport:{width:680,height:240}});w.on('pageerror',e=>errors.push(String(e)));await prepare(w,'zh',mode);await w.goto(base+'result.html');await w.waitForSelector('body[data-result-mode]');await audit(w,theme+'/popup-'+mode);await w.close();
  }
 }
 assert.ok(checked>70,'Audit must exercise the full settings and popup set');assert.ok(flipped>10,'Short-window menus must also open upwards');assert.deepEqual(errors,[]);
 console.log('PASS: '+checked+' dropdowns checked for clipping/overlap, including '+flipped+' upward menus, fonts, modal/detached settings, model/term/document windows and three popup types in light/dark themes.');
}finally{await browser.close()}})().catch(e=>{console.error(e);process.exitCode=1});
