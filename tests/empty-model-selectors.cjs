// Empty, installed and removed-model transitions in the shared local-model editors.
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const {pathToFileURL}=require('node:url'),{chromium}=require('playwright-core');
const {prepare}=require('./fixtures/mock-tauri.cjs');
const root=pathToFileURL(path.resolve(__dirname,'../web')+path.sep).href;
const catalogue={
 hymt:[{id:'1.8b-q4_k_m',name:'HY-MT1.5-1.8B · Q4_K_M'},{id:'7b-q6_k',name:'HY-MT1.5-7B · Q6_K'}],
 hymt3:[{id:'mt3-1.8b-q4_k_m',name:'Hy-MT3-1.8B · Q4_K_M'},{id:'mt3-7b-iq2',name:'Hy-MT3-7B · IQ2'}],
 paddleocr:[{id:'bf16',name:'PaddleOCR-VL-1.8 · BF16',format:'Safetensors'},{id:'gguf-q4_k_m',name:'PaddleOCR-VL-1.8 · Q4_K_M',quantization:'Q4_K_M',format:'GGUF'}]
};
async function fixture(page,lang){
 await prepare(page,lang);
 await page.addInitScript(catalogue=>{
  Object.assign(cfg,{translator_engine:'hymt',ocr_engine:'PaddleOCR-VL-1.8',api_presets:[],hymt_model_id:catalogue.hymt[0].id,hymt3_model_id:catalogue.hymt3[0].id,paddleocr_vl_model_id:'bf16',hymt_device:'cpu',hymt3_device:'cpu',paddleocr_vl_device:'cpu'});
  window.installedModels={hymt:[],hymt3:[],paddleocr:[]};
  window.modelInfo=family=>{
   const prefix=family==='paddleocr'?'paddleocr_vl':family;
   return{engine:family,models:catalogue[family].map(m=>({...m,size:1024,installed:installedModels[family].includes(m.id),available:true})),selected_model:cfg[prefix+'_model_id'],selected_device:cfg[prefix+'_device'],cpu_threads:cfg[prefix+'_cpu_threads']||0,cpu_installed:false,gpu_installed:false,devices:[{id:'cpu',name:'CPU'},{id:'Vulkan0',name:'NVIDIA Test GPU'}],cuda_devices:[{id:'cpu',name:'CPU'},{id:'cuda',name:'NVIDIA Test GPU'}]};
  };
  const original=__TAURI__.core.invoke;
  __TAURI__.core.invoke=async(cmd,args)=>{
   if(cmd==='hymt_options')return modelInfo(args.engine);
   if(cmd==='paddleocr_options')return modelInfo('paddleocr');
   if(cmd==='model_inventory')return{platform:'windows',api_presets:[],hymt_info:modelInfo('hymt'),hymt3_info:modelInfo('hymt3'),paddleocr_info:modelInfo('paddleocr')};
   if(cmd==='model_manager_view')return{category:'translation',engine:'hymt'};
   if(cmd==='settings_window_view')return{values:{}};
   if(cmd==='save_settings')for(const [key,value]of Object.entries(args.values))if(key.endsWith('_model_id')&&!value)throw Error('An empty display must not erase a saved model ID');
   return original(cmd,args);
  };
 },catalogue);
}
async function pick(page,select,value){const wrap=select.locator('..');await wrap.locator('.language-trigger').click();await wrap.locator(`.language-option[data-value="${value}"]`).click();}
async function refresh(page){await page.evaluate(()=>{PaperBridgeLocalModelOptions.refreshProfiles();});}
async function settle(page){await page.evaluate(async()=>{await PaperBridgeHymtOptions.settled();await PaperBridgeLocalModelOptions.settled();});}
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.PLAYWRIGHT_BROWSER||'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',headless:true});
 const errors=[];let scenes=0;
 try{
  for(const lang of ['zh','en','zht','ja'])for(const context of ['settings-modal','settings-detached','manager-modal','manager-detached']){
   const page=await browser.newPage({viewport:{width:1100,height:800}});page.on('pageerror',e=>errors.push(String(e)));await fixture(page,lang);
   const manager=context.startsWith('manager'),detached=context.endsWith('detached');
   await page.goto(root+(detached?(manager?'models.html':'settings-providers.html'):'index.html'));
   if(!detached){await page.click('#settings');await page.click(manager?'#tab-models':'#tab-providers');}
   for(const family of ['hymt','hymt3','paddleocr']){
    if(manager){
     await page.locator(`button[data-category=${family==='paddleocr'?'ocr':'translation'}]`).click();
     await page.locator('.manager-engines button').filter({hasText:family==='paddleocr'?'PaddleOCR-VL-1.8':family==='hymt3'?'HY-MT3':'HY-MT1.5'}).click();
    }else if(family!=='paddleocr')await pick(page,page.locator('#provider-select'),family);
    const host=page.locator(manager?(family==='paddleocr'?'.manager-paddle-options':'.manager-hymt-options'):(family==='paddleocr'?'#ocr-local-model-options':'#settings-providers [data-hymt-engine]'));
    const model=host.locator('[data-local-model=model]'),threads=host.locator('[data-local-model=threads]');
    await page.waitForFunction(selector=>{const e=document.querySelector(selector);return e&&!e.disabled;},manager?(family==='paddleocr'?'.manager-paddle-options [data-local-model=threads]':'.manager-hymt-options [data-local-model=threads]'):(family==='paddleocr'?'#ocr-local-model-options [data-local-model=threads]':'#settings-providers [data-hymt-engine] [data-local-model=threads]'));
    assert.equal(await model.inputValue(),'');assert.equal(await model.getAttribute('title'),'');assert.equal(await model.isDisabled(),true);
    assert.equal(await model.locator('..').locator('.language-current').innerText(),'');
    const prefix=family==='paddleocr'?'paddleocr_vl':family,key=prefix+'_model_id';
    const before=await page.evaluate(key=>cfg[key],key);
    await threads.fill('3');await threads.dispatchEvent('change');await settle(page);
    await pick(page,host.locator('[data-local-model=device]'),family==='paddleocr'?'cuda':'Vulkan0');await settle(page);
    assert.equal(await page.evaluate(key=>cfg[key],key),before,'Editing threads must preserve the configured installation target');
    assert.equal(await page.evaluate(key=>calls.filter(c=>c.cmd==='save_settings').every(c=>!Object.hasOwn(c.args.values,key)),key),true);
    assert.equal(await model.inputValue(),'');assert.equal(await model.isDisabled(),true);
    const installed=catalogue[family][1].id;
    await page.evaluate(({family,installed})=>{installedModels[family]=[installed];},{family,installed});await refresh(page);
    await model.waitFor({state:'attached'});await page.waitForFunction(selector=>!document.querySelector(selector).disabled,manager?(family==='paddleocr'?'.manager-paddle-options [data-local-model=model]':'.manager-hymt-options [data-local-model=model]'):(family==='paddleocr'?'#ocr-local-model-options [data-local-model=model]':'#settings-providers [data-hymt-engine] [data-local-model=model]'));
    assert.equal(await model.inputValue(),'','An installed alternative must not silently replace the saved selection');
    await pick(page,model,installed);await settle(page);
    assert.equal(await model.inputValue(),installed);assert.equal(await page.evaluate(key=>cfg[key],key),installed);
    assert.notEqual(await model.locator('..').locator('.language-current').innerText(),'');
    await page.evaluate(family=>{installedModels[family]=[];},family);await refresh(page);
    await page.waitForFunction(selector=>document.querySelector(selector).disabled,manager?(family==='paddleocr'?'.manager-paddle-options [data-local-model=model]':'.manager-hymt-options [data-local-model=model]'):(family==='paddleocr'?'#ocr-local-model-options [data-local-model=model]':'#settings-providers [data-hymt-engine] [data-local-model=model]'));
    assert.equal(await model.inputValue(),'');assert.equal(await model.getAttribute('title'),'');
    if(lang==='zh'&&context==='settings-detached'&&family==='paddleocr'){fs.mkdirSync('test-results',{recursive:true});await page.screenshot({path:'test-results/empty-model-selectors-zh.png'});}
    scenes++;
   }
   assert.equal(await page.evaluate(()=>calls.filter(c=>c.cmd==='model_control'||c.cmd==='model_tool').length),0,'Editing and refreshing never load or install a model');
   await page.close();
  }
  assert.deepEqual(errors,[]);console.log(`PASS: ${scenes} local model-selector journeys across four languages, modal/detached settings and model managers; blank missing selections, safe device/thread saves, installed selection and removal.`);
 }finally{await browser.close();}
})().catch(error=>{console.error(error);process.exitCode=1;});
