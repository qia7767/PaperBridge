// No downloads, model imports or real IPC. Validate the optional engine routes.
const assert=require('node:assert/strict'),path=require('node:path'),fs=require('node:fs');
const {pathToFileURL}=require('node:url'),{chromium}=require('playwright-core');
const {prepare}=require('./fixtures/mock-tauri.cjs');
const quantData=JSON.parse(fs.readFileSync(path.resolve(__dirname,'../engine/paddleocr-vl-gguf.json'),'utf8'));
const root=pathToFileURL(path.resolve(__dirname,'../web')+path.sep).href;
async function fixture(p,lang,mode='text'){
 await prepare(p,lang,mode);
 await p.addInitScript(quant=>{
  cfg.paddleocr_vl_device='cpu';cfg.paddleocr_vl_model_id='bf16';cfg.paddleocr_vl_cpu_threads=0;cfg.ocr_model_release_policy='window';cfg.ocr_model_idle_minutes=0;
  let state={paddleocr:'unloaded'},inventory={platform:'windows',paddleocr_device:'cpu',paddleocr_cpu:false,paddleocr_cuda:false,paddleocr_model:false,paddleocr_size:1928663007};
  const catalogue=[{id:'bf16',name:'PaddleOCR-VL-1.8 · BF16',format:'Safetensors',size:1928663007},...quant.models.map(m=>({...m,format:'GGUF',size:m.size+quant.projector.size}))];let installed=new Set();
  const original=__TAURI__.core.invoke;
  __TAURI__.core.invoke=async(cmd,args)=>{
   if(cmd==='model_inventory')return {...inventory,api_presets:[],paddleocr_info:{models:catalogue.map(m=>({...m,installed:installed.has(m.id),available:true})),devices:[{id:'cpu',name:'CPU'},{id:'Vulkan0',name:'NVIDIA Test GPU (8192 MiB, 4096 MiB free)'}],cuda_devices:[{id:'cpu',name:'CPU'},{id:'cuda',name:'NVIDIA Test GPU (8192 MiB, 4096 MiB free)',backend:'CUDA'}],selected_model:cfg.paddleocr_vl_model_id,selected_device:cfg.paddleocr_vl_device,cpu_threads:cfg.paddleocr_vl_cpu_threads,gguf_cpu_installed:inventory.gguf_cpu,gguf_gpu_installed:inventory.gguf_gpu}};
   if(cmd==='paddleocr_options'){const result=await __TAURI__.core.invoke('model_inventory');return result.paddleocr_info;}
   if(cmd==='model_manager_view')return{category:'ocr',engine:'paddleocr'};
   if(cmd==='model_states')return structuredClone(state);
   if(cmd==='model_control'){calls.push({cmd,args});state[args.engine]=args.action==='load'?'loaded':'unloaded';return structuredClone(state);}
   if(cmd==='model_tool'){calls.push({cmd,args});if(args.action==='paddleocr_cpu_install')inventory.paddleocr_cpu=true;if(args.action==='paddleocr_model_install'){inventory.paddleocr_model=true;installed.add(args.language);}if(args.action==='paddleocr_gguf_gpu_install')inventory.gguf_gpu=true;return inventory;}
   return original(cmd,args);
  };
 },quantData);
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
   await manager.waitForFunction(()=>document.querySelectorAll('tbody tr[data-kind=model]').length===19);
   assert.equal(await manager.locator('.manager-paddle-options .hymt-active-summary').isVisible(),false);
   assert.match(await manager.locator('tr[data-id=bf16]').textContent(),/BF16 · Safetensors/);
   assert.match(await manager.locator('tr[data-id=gguf-bf16]').textContent(),/BF16 · GGUF/);
   assert.deepEqual(await manager.locator('.manager-engine-actions button').allTextContents(),await manager.evaluate(()=>['检查引擎','选择已有程序'].map(PaperBridgeI18n.t)),'PaddleOCR uses the same action captions as other OCR engines, even before installation');
   const hints=await manager.locator('.manager-engine-actions button').evaluateAll(bs=>bs.map(b=>b.title));assert.equal(hints[0],await manager.evaluate(()=>PaperBridgeI18n.t('检查当前所选模型和运行设备对应的引擎，不加载模型或下载文件')));assert.equal(hints[1],await manager.evaluate(()=>PaperBridgeI18n.t('选择已安装 PaddleOCR-VL 的 Python 环境中的 python.exe；先校验环境，模型仍在本程序目录管理')));
   const centers=await manager.locator('.manager-engine-actions button').evaluateAll(bs=>bs.map(b=>{const r=b.getBoundingClientRect();return r.top+r.height/2}));assert.ok(Math.abs(centers[0]-centers[1])<1,'Both actions align on the same row');
   await manager.locator('tr[data-id=cpu] input').check();await manager.locator('tr[data-id=bf16] input').check();await manager.click('[data-act=install]');
   await manager.waitForFunction(()=>calls.some(c=>c.cmd==='model_tool'&&c.args.action==='paddleocr_model_install'));
   await manager.waitForFunction(()=>document.querySelector('tr[data-id=bf16] .model-status.installed'));
   await choose(manager,'.manager-status-filter','installed');
   assert.deepEqual(await manager.locator('tbody tr[data-id]').evaluateAll(rows=>rows.map(row=>row.dataset.id)),['cpu','bf16']);
   assert.equal(await manager.locator('.manager-filters .active').textContent(),await manager.evaluate(()=>PaperBridgeI18n.t('已安装')+' 2'));
   await manager.locator('.manager-filters button').nth(2).click();assert.equal(await manager.locator('.manager-status-filter').inputValue(),'available');
   assert.equal(await manager.locator('tbody .model-status.installed').count(),0);
   await manager.locator('.manager-search').fill('q8_0');assert.deepEqual(await manager.locator('tbody tr[data-id]').evaluateAll(rows=>rows.map(row=>row.dataset.id)),['gguf-q8_0']);
   await choose(manager,'.manager-status-filter','installed');assert.equal(await manager.locator('.manager-empty').count(),1,'Status and search filters combine');
   await manager.locator('.manager-search').fill('');await choose(manager,'.manager-status-filter','all');assert.equal(await manager.locator('tbody tr[data-id]').count(),23);
   assert.deepEqual(await manager.evaluate(()=>calls.filter(c=>c.cmd==='model_tool').map(c=>c.args.action)),['paddleocr_cpu_install','paddleocr_model_install']);
   await manager.locator('[data-tool=paddleocr_check]').click();await manager.waitForFunction(()=>calls.some(c=>c.cmd==='model_tool'&&c.args.action==='paddleocr_check')&&!document.querySelector('[data-tool=paddleocr_check]').disabled);
   await manager.locator('[data-tool=paddleocr_path]').click();await manager.waitForFunction(()=>calls.some(c=>c.cmd==='model_tool'&&c.args.action==='paddleocr_path')&&!document.querySelector('[data-tool=paddleocr_path]').disabled);await manager.locator('#toastDock .toast-close').evaluateAll(bs=>bs.forEach(b=>b.click()));
   await choose(manager,'[data-paddle=device]','cuda');
   await manager.waitForFunction(()=>cfg.paddleocr_vl_device==='cuda');
   assert.equal(await manager.locator('[data-paddle=device] option[value=cuda]').textContent(),'GPU · NVIDIA Test GPU (8192 MiB, 4096 MiB free)');
   assert.equal(await manager.evaluate(()=>document.documentElement.scrollWidth>innerWidth),false);
   if(lang==='zh'){fs.mkdirSync('test-results',{recursive:true});await manager.screenshot({path:'test-results/paddleocr-model-manager-zh.png'});}
   assert.equal(await manager.evaluate(()=>calls.filter(c=>c.cmd==='model_control').length),0);
   await manager.locator('tr[data-id=gguf-q4_k_m] input').check();await manager.locator('tr[data-id=gguf_gpu] input').check();await manager.click('[data-act=install]');
   await manager.waitForFunction(()=>calls.some(c=>c.cmd==='model_tool'&&c.args.language==='gguf-q4_k_m'));
   await manager.waitForFunction(()=>document.querySelector('[data-paddle=model] option[value=gguf-q4_k_m]')?.disabled===false);
   await choose(manager,'[data-paddle=model]','gguf-q4_k_m');await manager.waitForFunction(()=>cfg.paddleocr_vl_model_id==='gguf-q4_k_m'&&cfg.paddleocr_vl_device==='Vulkan0');
   assert.equal(await manager.locator('[data-tool=paddleocr_check]').isVisible(),true);assert.equal(await manager.locator('[data-tool=paddleocr_path]').count(),0,'GGUF engines do not offer a misleading Python executable selector');
   assert.equal(await manager.locator('[data-paddle=device] option[value=Vulkan0]').textContent(),'GPU · NVIDIA Test GPU (8192 MiB, 4096 MiB free)','Both backends share the GPU caption template');
   for(const progress of [{threads:1,transport:'pip',file:'torch.whl'},{threads:1,transport:'pip',file:'torch.whl',paused:true},{threads:8,transport:'range',file:'model.gguf'},{threads:4,transport:'range',file:'model.gguf'},{threads:1,transport:'stream',file:'model.gguf'},{file:'legacy.whl'}]){
    await manager.evaluate(progress=>emit('install-job-state',{active:true,id:'download-test',label:'paddleocr_cuda_install',target:'PaddleOCR-VL · GPU',configured_threads:8,status:progress.paused?'paused':'running',progress:{phase:'download',downloaded:1048576,total:2097152,...progress}}),progress);
    assert.equal(await manager.locator('.manager-download-threads').textContent(),await manager.evaluate(p=>(p.threads?PaperBridgeI18n.t('下载线程：{0} / {1}').replace('{0}',p.threads).replace('{1}',8):PaperBridgeI18n.t('下载线程上限：{0}').replace('{0}',8))+(p.transport==='pip'?' · '+PaperBridgeI18n.t('依赖下载'):''),progress));assert.match(await manager.locator('.manager-download-threads').getAttribute('title'),/8/);
    if(progress.paused)assert.equal(await manager.locator('[data-transfer=pause]').textContent(),await manager.evaluate(()=>PaperBridgeI18n.t('继续')));else assert.match(await manager.locator('.manager-message').textContent(),/1\.0 MB \/ 2\.0 MB/);
    await manager.locator('[data-category=translation]').click();assert.equal(await manager.locator('.manager-download-threads').isVisible(),true,'Shared progress stays visible across engine pages');await manager.locator('[data-category=ocr]').click();
   }
   await manager.evaluate(()=>emit('install-job-state',{active:true,id:'download-test',configured_threads:8,status:'running',progress:{phase:'verify',message:'正在校验'}}));assert.equal(await manager.locator('.manager-download-threads').isVisible(),false,'Non-download stages do not retain a stale thread count');
   await manager.evaluate(()=>emit('install-job-state',{active:false,id:'download-test',status:'completed'}));
   await manager.locator('.manager-engines button').filter({hasText:'PaddleOCR-VL-1.8'}).click();
   await manager.waitForFunction(()=>!document.querySelector('.manager-paddle-options').hidden);
   await manager.locator('[data-paddle=threads]').fill('3');await manager.locator('[data-paddle=threads]').dispatchEvent('change');await manager.waitForFunction(()=>cfg.paddleocr_vl_cpu_threads===3);
   assert.equal(await manager.evaluate(()=>calls.filter(c=>c.cmd==='model_control').length),0);
   if(lang==='zh')await manager.screenshot({path:'test-results/paddleocr-model-manager-zh.png'});
   await manager.close();
  }
  for(const theme of ['light','dark'])for(const standalone of [false,true]){
   const p=await browser.newPage({viewport:{width:970,height:435}});p.on('pageerror',e=>errors.push(String(e)));await prepare(p,'zh');await p.goto(root+(standalone?'models.html':'index.html'));
   if(!standalone){await p.click('#settings');await p.click('#tab-models');}
   await p.locator('.manager-engines button').filter({hasText:'RapidOCR'}).click();await p.evaluate(theme=>document.documentElement.dataset.theme=theme,theme);
   await p.locator('.manager-status-filter-row .language-trigger').click();
   assert.equal(await p.locator('.manager-status-filter-row .language-options button').evaluateAll(buttons=>buttons.every(button=>{const r=button.getBoundingClientRect();return [r.top+2,r.top+r.height/2,r.bottom-2].every(y=>button.contains(document.elementFromPoint(r.left+r.width/2,y)))})),true,'Every filter option stays above the task bar in a short '+(standalone?'standalone window':'settings dialog')+' ('+theme+')');
   await p.locator('.manager-status-filter-row .language-option[data-value=available]').click();assert.equal(await p.locator('.manager-status-filter').inputValue(),'available');assert.equal(await p.locator('.manager-empty').count(),1);
   assert.equal(await p.locator('.manager-table th:last-child').evaluate(el=>getComputedStyle(el).zIndex),'1','Closing the menu restores the normal header layer');
   await p.close();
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
