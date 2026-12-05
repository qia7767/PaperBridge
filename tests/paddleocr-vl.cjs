// No downloads, model imports or real IPC. Validate the optional engine routes.
const assert=require('node:assert/strict'),path=require('node:path'),fs=require('node:fs');
const {pathToFileURL}=require('node:url'),{chromium}=require('playwright-core');
const {prepare}=require('./fixtures/mock-tauri.cjs');
const root=pathToFileURL(path.resolve(__dirname,'../web')+path.sep).href;
async function fixture(p,lang,mode='text'){
 await prepare(p,lang,mode);
 await p.addInitScript(()=>{
  cfg.paddleocr_vl_device='cpu';cfg.ocr_model_release_policy='window';cfg.ocr_model_idle_minutes=0;
  let state={paddleocr:'unloaded'},inventory={platform:'windows',paddleocr_device:'cpu',paddleocr_cpu:false,paddleocr_cuda:false,paddleocr_model:false,paddleocr_size:1928663007};
  const original=__TAURI__.core.invoke;
  __TAURI__.core.invoke=async(cmd,args)=>{
   if(cmd==='model_inventory')return {...inventory,api_presets:[]};
   if(cmd==='model_manager_view')return{category:'ocr',engine:'paddleocr'};
   if(cmd==='model_states')return structuredClone(state);
   if(cmd==='model_control'){calls.push({cmd,args});state[args.engine]=args.action==='load'?'loaded':'unloaded';return structuredClone(state);}
   if(cmd==='model_tool'){calls.push({cmd,args});if(args.action==='paddleocr_cpu_install')inventory.paddleocr_cpu=true;if(args.action==='paddleocr_model_install')inventory.paddleocr_model=true;return inventory;}
   return original(cmd,args);
  };
 });
}
async function choose(p,id,value){const picker=p.locator(id).locator('..');await picker.locator('.language-trigger').click();await picker.locator(`.language-option[data-value="${value}"]`).click();}
(async()=>{
 const browser=await chromium.launch({executablePath:'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',headless:true});
 const errors=[];
 try{
  for(const lang of ['zh','en','zht','ja']){
   const p=await browser.newPage({viewport:{width:1100,height:800}});p.on('pageerror',e=>errors.push(String(e)));await fixture(p,lang);
   await p.goto(root+'index.html');await p.click('#settings');await p.click('#tab-providers');
   await choose(p,'#ocr-engine','PaddleOCR-VL-1.8');
   assert.equal(await p.locator('#ocr-model-controls').isVisible(),true);
   assert.equal(await p.locator('#ocr-model-release-settings').isVisible(),true);
   await p.click('#ocr-model-control');await p.waitForFunction(()=>document.getElementById('ocr-model-control').dataset.state==='loaded');
   assert.equal(await p.evaluate(()=>calls.find(c=>c.cmd==='model_control').args.engine),'paddleocr');
   await p.click('#ocr-model-control');await p.waitForFunction(()=>document.getElementById('ocr-model-control').dataset.state==='unloaded');
   assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='model_tool').length),0); // Selecting an engine never installs it.
   await p.close();
   const manager=await browser.newPage({viewport:{width:1100,height:800}});manager.on('pageerror',e=>errors.push(String(e)));await fixture(manager,lang);await manager.goto(root+'models.html');
   await manager.locator('tr[data-id=cpu] input').check();await manager.locator('tr[data-id=model] input').check();await manager.click('[data-act=install]');
   await manager.waitForFunction(()=>calls.some(c=>c.cmd==='model_tool'&&c.args.action==='paddleocr_model_install'));
   assert.deepEqual(await manager.evaluate(()=>calls.filter(c=>c.cmd==='model_tool').map(c=>c.args.action)),['paddleocr_cpu_install','paddleocr_model_install']);
   await choose(manager,'.manager-paddle-device select','cuda');
   await manager.waitForFunction(()=>cfg.paddleocr_vl_device==='cuda');
   assert.equal(await manager.evaluate(()=>document.documentElement.scrollWidth>innerWidth),false);
   if(lang==='zh'){fs.mkdirSync('test-results',{recursive:true});await manager.screenshot({path:'test-results/paddleocr-model-manager-zh.png'});}
   assert.equal(await manager.evaluate(()=>calls.filter(c=>c.cmd==='model_control').length),0);
   await manager.close();
  }
  for(const mode of ['text','ocr_only','dynamic']){
   const p=await browser.newPage();p.on('pageerror',e=>errors.push(String(e)));await fixture(p,'zh',mode);await p.goto(root+'result.html');
   await p.waitForFunction(()=>document.querySelector('#result-ocr-engine option[value="PaddleOCR-VL-1.8"]'));
   if(mode==='ocr_only')assert.equal(await p.locator('#engine option[value="PaddleOCR-VL-1.8"]').count(),1);
   await p.close();
  }
  assert.deepEqual(errors,[]);console.log('PaddleOCR-VL: four-language settings, resident controls, isolated installer, device selection and three popup catalogues passed');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1});
