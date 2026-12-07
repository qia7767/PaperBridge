// Exercise per-generation profiles through the shared settings and detached model UI.
// IPC is isolated: no model files are downloaded or loaded by this test.
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const {pathToFileURL}=require('node:url'),{chromium}=require('playwright-core');
const {prepare}=require('./fixtures/mock-tauri.cjs');
const catalogue=JSON.parse(fs.readFileSync(path.resolve(__dirname,'../src-tauri/src/hymt_catalog.json'),'utf8'));
const root=pathToFileURL(path.resolve(__dirname,'../web')+path.sep).href;
const output=path.resolve(__dirname,'../test-results');fs.mkdirSync(output,{recursive:true});
async function fixture(page,lang='zh'){
 await prepare(page,lang);
 await page.addInitScript(catalogue=>{
  Object.assign(cfg.platform,{tesseract_resident:true});Object.assign(cfg,{translator_engine:'hymt',hymt_model_id:'1.8b-q4_k_m',hymt_device:'Vulkan0',hymt_cpu_threads:2,hymt_preload:true,hymt3_model_id:'mt3-1.8b-q4_k_m',hymt3_device:'cpu',hymt3_cpu_threads:3,hymt3_preload:false});
  const state=window.fixtureModelStates={hymt:'loaded',hymt3:'unloaded',hymt_active:{hymt_model_id:'1.8b-q4_k_m',hymt_device:'Vulkan0',hymt_cpu_threads:2},hymt3_active:null},old=__TAURI__.core.invoke;
  window.optionsFor=engine=>({engine,models:catalogue.filter(m=>m.family===(engine==='hymt3'?'3':'1.5')).map(m=>({...m,installed:m.available!==false})),cpu_installed:engine==='hymt',gpu_installed:engine==='hymt',selected_model:cfg[engine+'_model_id'],selected_device:cfg[engine+'_device'],cpu_threads:cfg[engine+'_cpu_threads'],devices:[{id:'cpu',name:'CPU'},{id:'Vulkan0',name:'NVIDIA GeForce RTX 4060 Laptop GPU (7957 MiB, 7181 MiB free)'}],active:engine==='hymt'?{hymt_model_id:'1.8b-q4_k_m',hymt_device:'Vulkan0',hymt_cpu_threads:2}:null});
  __TAURI__.core.invoke=async(cmd,args)=>{
   if(cmd==='model_inventory'){calls.push({cmd,args});return{platform:'windows',hymt_info:optionsFor('hymt'),hymt3_info:optionsFor('hymt3'),api_presets:[]};}
   if(cmd==='hymt_options'){calls.push({cmd,args});const value=structuredClone(optionsFor(args.engine));if(window.delayOld&&args.engine==='hymt')await new Promise(r=>setTimeout(r,160));return value;}
   if(cmd==='model_manager_view')return{category:'translation',engine:'hymt3'};
   if(cmd==='model_states'){const snapshot=structuredClone(state);if(window.delayState){window.delayState=false;await new Promise(r=>setTimeout(r,120));}return snapshot;}
   if(cmd==='model_control'){calls.push({cmd,args});state[args.engine]=args.action==='load'?'loaded':'unloaded';state[args.engine+'_active']=args.action==='load'?{hymt_model_id:cfg[args.engine+'_model_id'],hymt_device:cfg[args.engine+'_device'],hymt_cpu_threads:cfg[args.engine+'_cpu_threads']}:null;return structuredClone(state);}
   return old(cmd,args);
  };
 },catalogue);
}
async function pick(page,id,value){const wrapper=page.locator(id).locator('..');await wrapper.locator('.language-trigger').click();await wrapper.locator('.language-option[data-value="'+value+'"]').click();}
async function save(page){await page.locator('#toastDock .toast-close').evaluateAll(buttons=>buttons.forEach(b=>b.click()));await page.click('#settings-save');}
async function settle(page){await page.evaluate(()=>PaperBridgeHymtOptions.settled());await page.waitForFunction(()=>![...document.querySelectorAll('.hymt-options:not([hidden]) [data-hymt=device]')].some(e=>e.disabled));}
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.PLAYWRIGHT_BROWSER||'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',headless:true}),errors=[];
 try{
  for(const lang of ['zh','en','zht','ja']){
   const p=await browser.newPage({viewport:{width:1050,height:720}});p.on('pageerror',e=>errors.push(String(e)));await fixture(p,lang);await p.goto(root+'index.html');await p.click('#settings');await p.click('#tab-providers');await settle(p);
   assert.equal(await p.locator('#provider-select option[value=hymt]').textContent(),'HY-MT1.5');
   assert.equal(await p.locator('#provider-select option[value=hymt3]').textContent(),'HY-MT3');
   assert.equal(await p.locator('#hymt-preload').isVisible(),true);assert.equal(await p.locator('#hymt3-preload').isVisible(),false);
   await pick(p,'#provider-select','hymt3');await settle(p);
   const host=p.locator('#settings-providers .hymt-options');
   assert.equal(await host.getAttribute('data-hymt-engine'),'hymt3');
   assert.equal(await host.locator('[data-hymt=model]').inputValue(),'mt3-1.8b-q4_k_m');
   assert.equal(await p.locator('#hymt-preload').isVisible(),false);assert.equal(await p.locator('#hymt3-preload').isVisible(),true);
   const select=host.locator('[data-hymt=device]');await select.evaluate(e=>{e.value='Vulkan0';e.dispatchEvent(new Event('change',{bubbles:true}))});await settle(p);
   assert.deepEqual(await p.evaluate(()=>[cfg.hymt_device,cfg.hymt3_device,cfg.hymt_model_id,cfg.hymt3_model_id]),['Vulkan0','Vulkan0','1.8b-q4_k_m','mt3-1.8b-q4_k_m']);
   assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='model_control').length),0,'Browsing profiles must never load or release a model');
   const painted=await select.locator('..').locator('.language-current>span').evaluate(e=>{const style=getComputedStyle(e),r=e.getBoundingClientRect();return{height:r.height,line:parseFloat(style.lineHeight)||parseFloat(style.fontSize)*1.6,whiteSpace:style.whiteSpace,ellipsis:style.textOverflow}});
   assert.equal(painted.whiteSpace,'nowrap');assert.equal(painted.ellipsis,'ellipsis');assert.ok(painted.height<=Math.max(28,painted.line+1),JSON.stringify(painted));
   assert.match(await select.locator('..').locator('.language-trigger').getAttribute('title'),/7181 MiB free/);
   await p.evaluate(()=>{fixtureModelStates.hymt3='loading';fixtureModelStates.hymt3_active={hymt_model_id:'mt3-1.8b-q4_k_m',hymt_device:'Vulkan0',hymt_cpu_threads:3};emit('model-state-changed',null)});
   await p.waitForFunction(()=>document.querySelector('#translation-model-control').dataset.state==='loading');
   assert.equal(await p.locator('#translation-model-control .model-load-spinner').count(),1);
   // Implicit CLI inference publishes its actual configuration without replacing the selection.
   await p.evaluate(()=>{fixtureModelStates.hymt3='running';fixtureModelStates.hymt3_active={hymt_model_id:'mt3-7b-iq2',hymt_device:'Vulkan0',hymt_cpu_threads:4};emit('model-state-changed',null)});
   const summary=p.locator('#translation-model-control');await p.waitForFunction(()=>document.querySelector('#translation-model-control').dataset.state==='running');
   await p.evaluate(async()=>{cfg.translator_engine='hymt3';await refreshStatus()});assert.match(await p.locator('#status-engine').innerText(),/HY-MT3 7B.*IQ2/i);assert.equal(await p.locator('#status-network').innerText(),'GPU');
   assert.equal(await host.locator('[data-hymt=model]').inputValue(),'mt3-1.8b-q4_k_m');
   assert.equal(await host.locator('.hymt-active-detail,.hymt-state-note').count(),0);assert.equal(await host.locator('.hymt-active-summary').isVisible(),false);
   assert.equal(await p.locator('#translation-model-state').count(),0);
   if(lang==='en')assert.doesNotMatch(await summary.innerText(),/\p{Script=Han}/u);
   await p.click('#translation-model-control');await p.waitForFunction(()=>document.querySelector('#translation-model-control').dataset.state==='unloaded');
   assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='model_control').at(-1).args.action),'cancel');
   assert.doesNotMatch(await p.locator('#status-engine').innerText(),/7B/);assert.equal(await p.locator('#status-dot').getAttribute('data-state'),'unloaded');
   await p.evaluate(()=>{window.delayState=true;refreshModelControls();fixtureModelStates.hymt3='loaded';fixtureModelStates.hymt3_active={hymt_model_id:'mt3-7b-iq2',hymt_device:'Vulkan0',hymt_cpu_threads:4};emit('model-state-changed',null)});
   await p.waitForFunction(()=>document.querySelector('#translation-model-control').dataset.state==='loaded');await p.waitForTimeout(160);
   assert.equal(await summary.getAttribute('data-state'),'loaded','Stale poll must not overwrite a state event');
   assert.match(await p.locator('#status-engine').innerText(),/7B.*IQ2/i);assert.equal(await p.locator('#status-dot').getAttribute('data-state'),'loaded');
   await p.evaluate(()=>{fixtureModelStates.hymt3='unloaded';fixtureModelStates.hymt3_active=null;emit('model-state-changed',null)});
   await p.waitForFunction(()=>document.querySelector('#translation-model-control').dataset.state==='unloaded');
   // A delayed old-family response must not replace the new family's options.
   await pick(p,'#provider-select','hymt');await settle(p);await p.evaluate(()=>{window.delayOld=true;document.querySelector('#settings-providers .hymt-options')._hymtOptions.refresh()});await pick(p,'#provider-select','hymt3');await settle(p);await p.waitForTimeout(200);
   assert.equal(await host.locator('[data-hymt=model]').inputValue(),'mt3-1.8b-q4_k_m');
   await p.click('#translation-model-control');await p.waitForFunction(()=>calls.some(c=>c.cmd==='model_control'));
   assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='model_control').at(-1).args.engine),'hymt3');
   assert.equal(await p.locator('#model-release-policy').inputValue(),'window');
   await pick(p,'#model-release-policy','idle');assert.equal(await p.locator('#model-idle-setting').isVisible(),true);await p.locator('#model-idle-minutes').fill('3');
   await save(p);await p.waitForFunction(()=>cfg.model_release_policy==='idle'&&cfg.model_idle_minutes===3);assert.equal(await p.locator('#settings-dialog').isVisible(),true);
   await pick(p,'#model-release-policy','window');await save(p);await p.waitForFunction(()=>cfg.model_release_policy==='window');
   await pick(p,'#provider-select','argos');assert.equal(await p.locator('#model-release-settings').isVisible(),true);
   await pick(p,'#provider-select','hymt3');
   for(const engine of ['RapidOCR','EasyOCR','Windows','Tesseract']){await pick(p,'#ocr-engine',engine);assert.equal(await p.locator('#ocr-model-release-settings').isVisible(),true);assert.equal(await p.locator('#ocr-model-release-policy').isEnabled(),true);}
   await pick(p,'#ocr-model-release-policy','idle');await p.locator('#ocr-model-idle-minutes').fill('2');
   await save(p);await p.waitForFunction(()=>cfg.ocr_model_release_policy==='idle'&&cfg.ocr_model_idle_minutes===2);assert.equal(await p.locator('#model-release-policy').inputValue(),'window');
   await p.evaluate(()=>{currentSettings.platform.tesseract_resident=false;syncModelReleasePolicy()});assert.equal(await p.locator('#ocr-model-release-policy').isDisabled(),true);assert.equal(await p.locator('#ocr-model-release-policy').inputValue(),'request');
   await save(p);await p.waitForFunction(()=>!document.querySelector('#settings-save').disabled);assert.equal(await p.evaluate(()=>cfg.ocr_model_release_policy),'idle');
   await p.evaluate(()=>{currentSettings.platform.tesseract_resident=true;syncModelReleasePolicy()});await pick(p,'#ocr-engine','RapidOCR');assert.equal(await p.locator('#ocr-model-release-policy').inputValue(),'idle');await save(p);await p.waitForFunction(()=>!document.querySelector('#settings-save').disabled);
   await pick(p,'#model-release-policy','idle');
   for(const id of ['model-idle-minutes','ocr-model-idle-minutes']){const input=p.locator('#'+id),wrapper=input.locator('..');assert.equal(await wrapper.getAttribute('class'),'number-control');assert.equal(await input.getAttribute('min'),'0');await input.fill('0');assert.equal(await wrapper.locator('[data-step="-1"]').isDisabled(),true);await wrapper.locator('[data-step="1"]').click();assert.equal(await input.inputValue(),'1');await wrapper.locator('[data-step="-1"]').click();assert.equal(await input.inputValue(),'0');}
   await save(p);await p.waitForFunction(()=>cfg.model_idle_minutes===0&&cfg.ocr_model_idle_minutes===0);
   await p.click('#settings-close');await p.click('#settings');await p.click('#tab-providers');
   for(const id of ['model-idle-minutes','ocr-model-idle-minutes']){assert.equal(await p.locator('#'+id).inputValue(),'0');assert.equal(await p.locator('#'+id).locator('..').locator('[data-step="-1"]').isDisabled(),true);}
   await p.screenshot({path:path.join(output,'hymt-families-settings-'+lang+'.png')});await p.close();
  }
  const p=await browser.newPage({viewport:{width:1000,height:680}});p.on('pageerror',e=>errors.push(String(e)));await fixture(p);await p.goto(root+'models.html');await p.waitForSelector('tr[data-id="mt3-1.8b-q4_k_m"]');
  assert.deepEqual(await p.locator('.manager-engines button').allTextContents(),['HY-MT1.5','HY-MT3','Argos']);
  assert.equal(await p.locator('tr[data-id="1.8b-q4_k_m"]').count(),0);
  assert.equal(await p.locator('.manager-hymt-options').isVisible(),true);
  await p.evaluate(()=>{fixtureModelStates.hymt3='running';fixtureModelStates.hymt3_active={hymt_model_id:'mt3-7b-iq2',hymt_device:'Vulkan0',hymt_cpu_threads:0};emit('model-state-changed',null)});
  await p.waitForFunction(()=>document.querySelector('.manager-hymt-options .hymt-active-summary').dataset.state==='running');
  assert.equal(await p.locator('.manager-hymt-options .hymt-active-summary').isVisible(),false);
  assert.equal(await p.locator('.manager-hymt-options .hymt-active-detail,.manager-hymt-options .hymt-state-note').count(),0);
  assert.equal(await p.locator('.manager-hymt-options [data-hymt=model]').inputValue(),'mt3-1.8b-q4_k_m');
  assert.equal(await p.locator('tr[data-id="mt3-30b-a3b-iq2"] input').isDisabled(),true);
  await p.locator('tr[data-id=cpu_runtime] input').check();await p.locator('[data-act=install]').click();await p.waitForFunction(()=>calls.some(c=>c.cmd==='model_tool'&&c.args.action==='hymt3_cpu_install'));
  await p.waitForFunction(()=>!document.querySelector('[data-act=install]').disabled);
  await p.locator('.manager-engines button').filter({hasText:'HY-MT1.5'}).click();await p.waitForSelector('tr[data-id="1.8b-q4_k_m"]');
  assert.equal(await p.locator('tr[data-id="mt3-1.8b-q4_k_m"]').count(),0);
  assert.equal(await p.locator('.manager-hymt-options [data-hymt=model]').inputValue(),'1.8b-q4_k_m');
  await p.screenshot({path:path.join(output,'hymt-families-detached.png')});await p.close();
  // Shared engine catalogue reaches all three fully featured popup types.
  for(const mode of ['text','ocr','dynamic']){
   const p=await browser.newPage();p.on('pageerror',e=>errors.push(String(e)));await fixture(p);await p.addInitScript(mode=>{job.mode=mode;job.engine='hymt3'},mode);await p.goto(root+'result.html');await p.waitForSelector('body[data-result-mode]');
   assert.deepEqual(await p.locator('#engine option').evaluateAll(options=>options.filter(o=>['hymt','hymt3'].includes(o.value)).map(o=>o.textContent)),['HY-MT1.5','HY-MT3']);await p.close();
  }
  for(const family of ['hymt','hymt3']){
   const p=await browser.newPage();p.on('pageerror',e=>errors.push(String(e)));await fixture(p);
   await p.addInitScript(family=>{cfg.translator_engine=family;cfg[family+'_device']='cpu';window.missingGpu=true;const original=optionsFor;window.optionsFor=engine=>{const value=original(engine);return{...value,gpu_installed:true,devices:missingGpu?[{id:'cpu',name:'CPU'}]:value.devices};};},family);
   await p.goto(root+'index.html');await p.click('#settings');await p.click('#tab-providers');
   const device=p.locator('#settings-providers .hymt-options [data-hymt=device]');await p.waitForFunction(()=>document.querySelector('#settings-providers .hymt-options [data-hymt=device]')?.options.length===1);assert.equal(await device.inputValue(),'cpu');
   await p.evaluate(()=>missingGpu=false);await p.click('#settings-cancel');await p.click('#settings');
   await p.waitForFunction(()=>document.querySelector('#settings-providers .hymt-options [data-hymt=device] option[value=Vulkan0]'));assert.match(await device.locator('option[value=Vulkan0]').textContent(),/7181 MiB free/);assert.equal(await device.inputValue(),'cpu','Refreshing devices preserves the user selection');
   assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='save_settings').length),0,'A device refresh does not write configuration or load a model');await p.close();
  }
  assert.deepEqual(errors,[]);console.log('PASS: independent HY-MT profiles, on-demand and resident state events, actual model/device vs selection, cancellation and stale-poll isolation, separate install routes, compact GPU names, device recovery on settings reopen and four-language UI.');
 }finally{await browser.close()}
})().catch(error=>{console.error(error);process.exitCode=1});
