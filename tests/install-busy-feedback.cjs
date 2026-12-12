// Busy clicks must explain the shared installer lock without changing a submitted batch.
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const {pathToFileURL}=require('node:url'),{chromium}=require('playwright-core');
const {prepare}=require('./fixtures/mock-tauri.cjs');
const root=pathToFileURL(path.resolve(__dirname,'../web')+path.sep).href;
const title={zh:'已有下载或安装任务正在进行',en:'A download or installation is already in progress',zht:'已有下載或安裝工作正在進行',ja:'ダウンロードまたはインストールが進行中です'};
async function setup(page,lang,detached){
 await prepare(page,lang);
 await page.addInitScript(()=>{
  window.installState={active:false};window.installMode='hold';window.gates=[];window.requested=[];
  const models=['1.8b-q4_k_m','1.8b-q6_k','1.8b-q8_0'].map((id,i)=>({id,name:'Test model '+String.fromCharCode(65+i),size:1024,installed:false,available:true}));
  const info={engine:'hymt',models,selected_model:models[0].id,selected_device:'cpu',devices:[{id:'cpu',name:'CPU'}],cpu_installed:true,gpu_installed:true};
  const original=__TAURI__.core.invoke;
  __TAURI__.core.invoke=async(cmd,args)=>{
   if(cmd==='model_inventory')return{platform:'windows',api_presets:[],hymt_info:info};
   if(cmd==='model_manager_view')return{category:'translation',engine:'hymt'};
   if(cmd==='hymt_options')return info;
   if(cmd==='install_job_state')return structuredClone(installState);
   if(cmd==='model_tool'&&args.action==='hymt_model_install'){
    requested.push(args.language);
    if(installMode==='reject')throw '另一个模型任务正在运行';
    return new Promise(resolve=>gates.push(resolve));
   }
   return original(cmd,args);
  };
 });
 await page.goto(root+(detached?'models.html':'index.html'));
 if(!detached){await page.click('#settings');await page.click('#tab-models');await page.locator('button[data-category=translation]').click();}
 await page.waitForSelector('tr[data-id="1.8b-q4_k_m"]');
}
async function physicalClick(locator,page){const r=await locator.boundingBox();assert.ok(r);await page.mouse.click(r.x+r.width/2,r.y+r.height/2);}
async function hint(page,lang){const toast=page.locator('#toastDock [data-notice-key=model-install-busy]');await toast.waitFor();assert.equal(await toast.locator('.toast-title').innerText(),title[lang]);assert.match(await toast.getAttribute('class'),/info/);assert.equal(await toast.count(),1);}
async function clearNotices(page){await page.locator('#toastDock .toast-close').evaluateAll(bs=>bs.forEach(b=>b.click()));await page.waitForTimeout(500);}
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.PLAYWRIGHT_BROWSER||'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',headless:true});const errors=[];let scenes=0;
 try{
  for(const lang of Object.keys(title))for(const detached of [false,true]){
   const p=await browser.newPage({viewport:{width:1100,height:800}});p.on('pageerror',e=>errors.push(String(e)));await setup(p,lang,detached);
   const install=p.locator('[data-act=install]');
   // A shared running/paused job remains explainable to mouse and keyboard users.
   await p.evaluate(()=>{installState={active:true,id:'other-window',status:'running',target:'PaddleOCR-VL-1.8 · BF16',progress:{phase:'download',file:'model.gguf',downloaded:10,total:100}};emit('install-job-state',installState);});
   assert.equal(await install.evaluate(b=>b.disabled),false);assert.equal(await install.getAttribute('aria-disabled'),'true');assert.ok(await install.evaluate(b=>Number(getComputedStyle(b).opacity)<1));
   await physicalClick(install,p);await hint(p,lang);assert.deepEqual(await p.evaluate(()=>requested),[]);
   await p.evaluate(()=>{installState.status='paused';emit('install-job-state',installState);});await physicalClick(install,p);await hint(p,lang);
   await install.focus();await p.keyboard.press('Enter');await hint(p,lang);assert.deepEqual(await p.evaluate(()=>requested),[]);
   await p.evaluate(()=>{installState={active:false};emit('install-job-state',installState);});await p.waitForFunction(()=>document.querySelector('[data-act=install]').getAttribute('aria-disabled')==='false');await clearNotices(p);
   // A stale window must query the current shared state before dispatching an installation.
   await p.locator('tr[data-id="1.8b-q4_k_m"] input').check();await p.evaluate(()=>{installState={active:true,id:'unsignalled',status:'running'};});
   await install.click();await hint(p,lang);assert.deepEqual(await p.evaluate(()=>requested),[]);
   await p.evaluate(()=>{installState={active:false};emit('install-job-state',installState);});await p.waitForFunction(()=>document.querySelector('[data-act=install]').getAttribute('aria-disabled')==='false');await clearNotices(p);
   // The batch captured at submission is unchanged by a later selection and repeated click.
   await p.locator('tr[data-id="1.8b-q4_k_m"] input').check();await p.locator('tr[data-id="1.8b-q6_k"] input').check();await install.click();
   await p.waitForFunction(()=>requested.length===1);assert.deepEqual(await p.evaluate(()=>requested),['1.8b-q4_k_m']);
   await p.locator('tr[data-id="1.8b-q8_0"] input').check();await physicalClick(install,p);await hint(p,lang);assert.equal(await p.evaluate(()=>requested.length),1);
   await p.evaluate(()=>gates.shift()({}));await p.waitForFunction(()=>requested.length===2);assert.deepEqual(await p.evaluate(()=>requested),['1.8b-q4_k_m','1.8b-q6_k']);
   await p.evaluate(()=>gates.shift()({}));await p.waitForFunction(()=>document.querySelector('[data-act=install]').getAttribute('aria-disabled')==='false');assert.equal(await p.evaluate(()=>requested.length),2);await clearNotices(p);
   // A backend lock racing the preflight still yields the same information notice.
   await p.locator('tr[data-id="1.8b-q4_k_m"] input').check();await p.evaluate(()=>{installMode='reject';});await install.click();await hint(p,lang);
   await p.waitForFunction(()=>document.querySelector('[data-act=install]').getAttribute('aria-disabled')==='false');
   if(lang==='zh'&&detached){fs.mkdirSync('test-results',{recursive:true});await p.screenshot({path:'test-results/install-busy-feedback-zh.png'});}
   scenes++;await p.close();
  }
  assert.deepEqual(errors,[]);console.log(`PASS: ${scenes} install-busy journeys: mouse/keyboard notices, paused/shared jobs, stale-state preflight, preserved sequential batches and backend-lock races in four languages and both manager windows.`);
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
