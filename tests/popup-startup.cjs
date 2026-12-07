// Delayed IPC must never reveal a popup with the default skin or geometry.
const assert=require('node:assert/strict'),path=require('node:path');
const {pathToFileURL}=require('node:url'),{chromium}=require('playwright-core'),{prepare}=require('./fixtures/mock-tauri.cjs');
const url=pathToFileURL(path.resolve(__dirname,'../web/result.html')).href;
async function setup(p,mode,replacement=false){
 await prepare(p,'zh',mode);
 await p.addInitScript(replacement=>{
  cfg.theme='dark';cfg.result_styles=Object.fromEntries(['translation','ocr_only','dynamic'].map(k=>[k,{preset_priority:true,window_shadow:false,background:'#123456',background_opacity:0,border:'#ff0000',border_opacity:0,source:{font:'Times New Roman',size:18},target:{font:'Yu Gothic',size:20}}]));
  job.window_options={scale:1.2,library:'核物理',immersive:job.mode==='dynamic'};
  let settingsGate=new Promise(resolve=>window.releaseSettings=resolve),jobGate=new Promise(resolve=>window.releaseJob=resolve);
  window.startupFrames=[];window.startupStages={};const original=__TAURI__.core.invoke;
  __TAURI__.core.invoke=async(cmd,args)=>{
   if(cmd==='get_settings'){await settingsGate;return original(cmd,args)}
   if(cmd==='get_result'&&replacement){const old=structuredClone(job);await jobGate;return old}
   if(cmd==='result_set_shadow'||cmd==='result_toolbar_constraints'||cmd==='result_fit'){
    await new Promise(r=>setTimeout(r,25));startupStages[cmd]=true;
   }
   if(cmd==='glossary_action'&&args.action==='preferences'){await new Promise(r=>setTimeout(r,65));return {groups:['核物理']}}
   if(cmd==='result_ready'){
    const main=document.querySelector('.result-main');startupFrames.push({revision:args.revision,loading:document.documentElement.hasAttribute('data-result-loading'),background:getComputedStyle(main).backgroundColor,border:getComputedStyle(main).borderTopColor,scale:document.getElementById('font-scale').textContent,library:document.getElementById('result-library').value,stages:{...startupStages}});
    calls.push({cmd,args});return true;
   }
   return original(cmd,args);
  };
 },replacement);
}
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.PLAYWRIGHT_BROWSER||'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',headless:true});
 try{
  for(const mode of ['text','ocr_only','dynamic']){
   const p=await browser.newPage();const errors=[];p.on('pageerror',e=>errors.push(String(e)));await setup(p,mode);await p.goto(url);await p.waitForSelector('body[data-result-mode]');
   assert.equal(await p.locator('.result-main').evaluate(e=>getComputedStyle(e).opacity),'0');assert.equal(await p.evaluate(()=>startupFrames.length),0);
   await p.evaluate(()=>releaseSettings());await p.waitForFunction(()=>calls.some(c=>c.cmd==='result_presented'));
   const frames=await p.evaluate(()=>startupFrames);assert.equal(frames.length,1);const f=frames[0];assert.equal(f.loading,false);assert.match(f.background,/rgba\(.+, 0\)/);assert.match(f.border,/rgba\(.+, 0\)/);assert.equal(f.scale,'120%');assert.equal(f.library,'核物理');
   for(const stage of ['result_set_shadow','result_toolbar_constraints','result_fit'])assert.equal(f.stages[stage],true,stage+' must finish before reveal');
   assert.deepEqual(errors,[]);await p.close();
  }
  const p=await browser.newPage();await setup(p,'text',true);await p.goto(url);await p.waitForFunction(()=>handlers['result-replace']?.length);
  await p.evaluate(()=>{emit('result-replace',{...job,source:'newest screenshot',job_revision:2});releaseJob();releaseSettings()});await p.waitForFunction(()=>calls.some(c=>c.cmd==='result_presented'&&c.args.revision===2));
  assert.deepEqual(await p.evaluate(()=>startupFrames.map(f=>f.revision)),[2]);assert.equal(await p.locator('#source-text').inputValue(),'newest screenshot');
  console.log('PASS: no default-skin reveal while settings are pending; all three popup types await skin/shadow/fonts/layout/fit; early replacement reveals the newest job.');
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
