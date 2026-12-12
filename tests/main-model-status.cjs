const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
const {pathToFileURL}=require('node:url');
const {chromium}=require('playwright-core');
const {prepare}=require('./fixtures/mock-tauri.cjs');
const url=pathToFileURL(path.resolve(__dirname,'../web/index.html')).href;
const missing={zh:'未安装模型',en:'Model not installed',zht:'尚未安裝模型',ja:'モデル未インストール'};
const missingEngine={zh:'未安装引擎',en:'Engine not installed',zht:'尚未安裝引擎',ja:'エンジン未インストール'};

(async()=>{
 const browser=await chromium.launch({executablePath:'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',headless:true});
 const errors=[];let scenes=0;
 try{
  for(const lang of Object.keys(missing))for(const family of ['hymt','hymt3']){
   const page=await browser.newPage({viewport:{width:1050,height:760}});
   page.on('pageerror',e=>errors.push(String(e)));
   await prepare(page,lang);
   await page.addInitScript(family=>{
    Object.assign(cfg,{translator_engine:family,api_presets:[],hymt_model_id:'1.8b-q4_k_m',hymt3_model_id:'mt3-1.8b-q4_k_m',hymt_device:'cpu',hymt3_device:'Vulkan0'});
    window.statusFixture={hymt:'unloaded',hymt3:'unloaded',hymt_active:null,hymt3_active:null,
     hymt_installation:{model_id:'1.8b-q4_k_m',model_installed:false,engine_installed:false},
     hymt3_installation:{model_id:'mt3-1.8b-q4_k_m',model_installed:false,engine_installed:false}};
    const original=__TAURI__.core.invoke;
    __TAURI__.core.invoke=async(cmd,args)=>cmd==='model_states'?structuredClone(statusFixture):original(cmd,args);
   },family);
   await page.goto(url);
   const text=page.locator('#status-engine'),network=page.locator('#status-network');
   await page.waitForFunction(expected=>document.querySelector('#status-engine').textContent===expected,missing[lang]);
   assert.equal(await network.isVisible(),false);
   assert.equal(await page.locator('#status-network').evaluate(e=>e.previousElementSibling.hidden),true);
   assert.equal(await page.locator('#status-dot').getAttribute('data-state'),'unloaded');
   assert.equal(await page.locator('#status-dot').getAttribute('aria-label'),missing[lang]);
   assert.doesNotMatch(await text.innerText(),/1\.8B|Q4_K_M|HY-MT/);

   await page.evaluate(async family=>{statusFixture[family+'_installation'].model_installed=true;await refreshStatus();},family);
   assert.match(await text.innerText(),/1\.8B.*Q4_K_M/);
   assert.equal(await network.innerText(),missingEngine[lang]);
   await page.evaluate(async family=>{statusFixture[family+'_installation'].engine_installed=true;await refreshStatus();},family);
   assert.equal(await network.innerText(),family==='hymt'?'CPU':'GPU');
   assert.equal(await network.isVisible(),true);
   assert.equal(await page.locator('#status-dot').getAttribute('data-state'),'unloaded');

   for(const phase of ['loading','loaded','running']){
    await page.evaluate(async({family,phase})=>{
     statusFixture[family]=phase;
     statusFixture[family+'_active']={hymt_model_id:family==='hymt3'?'mt3-7b-iq2':'7b-q6_k',hymt_device:'Vulkan0'};
     statusFixture[family+'_installation'].model_installed=false;
     await refreshStatus();
    },{family,phase});
    assert.match(await text.innerText(),/7B/);
    assert.equal(await network.innerText(),'GPU');
    assert.equal(await page.locator('#status-dot').getAttribute('data-state'),phase);
   }
   await page.evaluate(async family=>{statusFixture[family]='unloaded';statusFixture[family+'_active']=null;await refreshStatus();},family);
   assert.equal(await text.innerText(),missing[lang]);
   assert.equal(await network.isVisible(),false);
   if(lang==='zh'&&family==='hymt'){fs.mkdirSync('test-results',{recursive:true});await page.screenshot({path:'test-results/main-model-not-installed-zh.png'});}
   await page.evaluate(async()=>{cfg.translator_engine='google';await refreshStatus();});
   assert.equal(await text.innerText(),'Google');
   assert.equal(await network.isVisible(),true);
   assert.equal(await page.locator('#status-dot').getAttribute('data-state'),'online');
   scenes++;await page.close();
  }
  assert.deepEqual(errors,[]);
  console.log('PASS: '+scenes+' main-status journeys: clean installs, missing engines, installed/unloaded models, active-model priority, unloading and online transitions in four languages.');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1});
