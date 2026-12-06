// Scope and synchronization checks for the shared local-model settings page.
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const {pathToFileURL}=require('node:url'),{chromium}=require('playwright-core'),{prepare}=require('./fixtures/mock-tauri.cjs');
const root=pathToFileURL(path.resolve(__dirname,'../web')+path.sep).href;
const fieldKeys=Object.keys(JSON.parse(fs.readFileSync(path.resolve(__dirname,'../web/settings-page-fields.json'),'utf8')).providers);
async function setup(p,lang,detached=false){
 await prepare(p,lang);
 await p.addInitScript(({fieldKeys,detached})=>{
  Object.assign(cfg,{theme:'light',translator_engine:'hymt3',ocr_engine:detached?'PaddleOCR-VL-1.8':'RapidOCR',model_release_policy:'window',model_idle_minutes:5,ocr_model_release_policy:'window',ocr_model_idle_minutes:5,paddleocr_vl_model_id:'gguf-q4_k_m',paddleocr_vl_device:'cpu',paddleocr_vl_cpu_threads:2});
  let state={paddleocr:'unloaded'};
  const info=()=>({engine:'paddleocr',models:[{id:'bf16',name:'PaddleOCR-VL-1.8 · BF16',format:'Safetensors',installed:true},{id:'gguf-q4_k_m',name:'PaddleOCR-VL-1.8 · Q4_K_M',quantization:'Q4_K_M',format:'GGUF',installed:true},{id:'gguf-q8_0',name:'PaddleOCR-VL-1.8 · Q8_0',quantization:'Q8_0',format:'GGUF',installed:true}],devices:[{id:'cpu',name:'CPU'},{id:'Vulkan0',name:'NVIDIA Test GPU'}],selected_model:cfg.paddleocr_vl_model_id,selected_device:cfg.paddleocr_vl_device,cpu_threads:cfg.paddleocr_vl_cpu_threads});
  const original=__TAURI__.core.invoke;
  __TAURI__.core.invoke=async(cmd,args)=>{
   if(cmd==='paddleocr_options'){calls.push({cmd,args});return structuredClone(info());}
   if(cmd==='hymt_options'){const engine=args?.engine||'hymt',model=engine==='hymt3'?'mt3-1.8b-q4_k_m':'1.8b-q4_k_m';return{engine,models:[{id:model,name:engine==='hymt3'?'HY-MT3 · Q4_K_M':'HY-MT1.5 · Q4_K_M',installed:true}],selected_model:model,selected_device:'cpu',cpu_threads:0,devices:[{id:'cpu',name:'CPU'}],gpu_installed:true};}
   if(cmd==='model_states')return state;
   if(cmd==='model_control'){calls.push({cmd,args});state[args.engine]=args.action==='load'?'loaded':'unloaded';return {...state};}
   if(cmd==='settings_window_view')return{page:'providers',values:{ocr_engine:'PaddleOCR-VL-1.8',translator_engine:'hymt3',ocr_model_release_policy:'idle',ocr_model_idle_minutes:0}};
   if(cmd==='save_settings'){const result=await original(cmd,args);emit('settings-page-saved',{page:'providers',values:Object.fromEntries(fieldKeys.filter(k=>k in cfg).map(k=>[k,cfg[k]]))});return result;}
   return original(cmd,args);
  };
 },{fieldKeys,detached});
}
async function choose(p,id,value){const picker=p.locator(id).locator('..'),trigger=picker.locator('.language-trigger');await trigger.scrollIntoViewIfNeeded();await p.evaluate(()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r))));await trigger.click();await picker.locator('.language-option[data-value="'+value+'"]').click();}
async function settle(p){await p.evaluate(()=>Promise.all([PaperBridgeLocalModelOptions.settled(),PaperBridgeHymtOptions.settled()]));}
(async()=>{
 const browser=await chromium.launch({executablePath:'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',headless:true}),errors=[];
 try{
  for(const lang of ['zh','en','zht','ja']){
   const p=await browser.newPage({viewport:{width:1050,height:850}});p.on('pageerror',e=>{errors.push(String(e));console.error('PAGEERROR',String(e));});await setup(p,lang);await p.goto(root+'index.html');await p.click('#settings');await p.click('#tab-providers');
   assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='paddleocr_options').length),0);
   await choose(p,'#ocr-engine','PaddleOCR-VL-1.8');
   await p.waitForFunction(()=>document.querySelector('#ocr-local-model-options [data-paddle=model]')?.value==='gguf-q4_k_m');
   for(const selector of ['#ocr-local-model-options [data-paddle=model]','#ocr-local-model-options [data-paddle=device]','#ocr-local-model-options [data-paddle=threads]','#ocr-model-release-settings'])assert.equal(await p.locator(selector).evaluate(e=>e.tagName==='SELECT'?Boolean(e.parentElement.querySelector('.language-trigger')?.getClientRects().length):Boolean(e.getClientRects().length)),true,selector);
   const row=p.locator('#ocr-local-model-options');await choose(p,'#ocr-local-model-options [data-paddle=device]','Vulkan0');await settle(p);
   await row.locator('[data-paddle=threads]').fill('3');await row.locator('[data-paddle=threads]').press('Tab');await settle(p);
   assert.equal(await p.evaluate(()=>cfg.paddleocr_vl_device),'Vulkan0');assert.equal(await p.evaluate(()=>cfg.paddleocr_vl_cpu_threads),3);
   await choose(p,'#ocr-model-release-policy','idle');await p.locator('#ocr-model-idle-minutes').fill('0');
   assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='model_control').length),0);
   await p.locator('#settings-providers .settings-page-detach').click();
   const view=await p.evaluate(()=>calls.find(c=>c.cmd==='open_settings_window').args);
   assert.equal(view.page,'providers');assert.equal(view.view.values.ocr_model_idle_minutes,0);assert.equal(view.view.values.ocr_engine,'PaddleOCR-VL-1.8');assert.ok(!('theme' in view.view.values));
   const y=await p.locator('#settings-providers>.settings-section-heading').evaluate(e=>[...e.children].map(c=>{const r=c.getBoundingClientRect();return r.top+r.height/2}));assert.ok(Math.abs(y[0]-y[1])<1);
   await p.close();
   const w=await browser.newPage({viewport:{width:940,height:780}});w.on('pageerror',e=>{errors.push(String(e));console.error('PAGEERROR',String(e));});await setup(w,lang,true);await w.goto(root+'settings-providers.html');
   await w.waitForFunction(()=>document.querySelector('#settings-dialog').open&&document.querySelector('#ocr-local-model-options [data-paddle=model]')?.value==='gguf-q4_k_m');
   assert.equal(await w.locator('.manager-window-controls button').count(),3);assert.equal(await w.locator('#ocr-model-idle-minutes').inputValue(),'0');
   await choose(w,'#ocr-local-model-options [data-paddle=model]','gguf-q8_0');await settle(w);assert.equal(await w.evaluate(()=>cfg.paddleocr_vl_model_id),'gguf-q8_0');
   await w.evaluate(()=>document.getElementById('theme').value='dark');
   await w.locator('#toastDock .toast-close').evaluateAll(buttons=>buttons.forEach(b=>b.click()));await w.click('#settings-save');await w.waitForFunction(()=>!document.getElementById('settings-save').disabled);
   const values=await w.evaluate(()=>calls.filter(c=>c.cmd==='save_settings').at(-1).args.values);assert.ok(Object.keys(values).every(k=>fieldKeys.includes(k)));assert.ok(!('theme' in values));assert.equal(await w.evaluate(()=>cfg.theme),'light');
   await choose(w,'#ocr-model-release-policy','app');
   await w.evaluate(()=>{Object.assign(cfg,{ocr_model_release_policy:'window',paddleocr_vl_model_id:'gguf-q4_k_m'});emit('settings-page-saved',{page:'providers',values:{ocr_model_release_policy:'window',paddleocr_vl_model_id:'gguf-q4_k_m'}});});
   await w.waitForFunction(()=>document.querySelector('#ocr-local-model-options [data-paddle=model]').value==='gguf-q4_k_m');assert.equal(await w.locator('#ocr-model-release-policy').inputValue(),'app');
   assert.equal(await w.evaluate(()=>calls.filter(c=>c.cmd==='model_control').length),0);
   if(lang==='zh'){fs.mkdirSync('test-results',{recursive:true});await w.screenshot({path:'test-results/providers-window-zh.png'});}
   if(lang==='en'){
    const titles=await w.locator('.settings-page-title').textContent();assert.ok(!/\p{Script=Han}/u.test(titles));
    await w.evaluate(async()=>{
     PaperBridgeEngines.registerLocal('FutureOCR',{name:'Future OCR',category:'ocr',runtimeKey:'futureocr',options:'future',configurable:true});
     PaperBridgeLocalModelOptions.registerSettingsRenderer('future',{mount:host=>PaperBridgeLocalModelOptions.mount(host,{models:[{id:'small',name:'Small',installed:true}],devices:[{id:'cpu',name:'CPU'}],selected_model:'small',selected_device:'cpu',cpu_threads:0},{label:'Future OCR model',stateKey:'futureocr',fields:{model:'future_model',device:'future_device',threads:'future_threads'},read:async()=>({})})});
     await PaperBridgeEngines.refresh(cfg);
    });
    await choose(w,'#ocr-engine','FutureOCR');for(const selector of ['[data-local-model=model]','[data-local-model=device]','[data-local-model=threads]'])assert.equal(await w.locator('#ocr-local-model-options '+selector).evaluate(e=>e.tagName==='SELECT'?Boolean(e.parentElement.querySelector('.language-trigger')?.getClientRects().length):Boolean(e.getClientRects().length)),true,selector);assert.equal(await w.locator('#ocr-model-release-settings').isVisible(),true);
   }
   await w.close();
  }
  assert.deepEqual(errors,[]);console.log('PASS: four-language provider window, shared model controls, idle timeout, scoped saves, draft preservation, profile synchronization, lazy reads and future local-engine registration');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1});
