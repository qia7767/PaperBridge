// API setup must work on a clean installation as well as with saved presets.
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
const {pathToFileURL}=require('node:url');
const {chromium}=require('playwright-core');
const {prepare}=require('./fixtures/mock-tauri.cjs');
const root=pathToFileURL(path.resolve(__dirname,'../web')+path.sep).href;
const labels={zh:'API 预设',en:'API preset',zht:'API 預設',ja:'API プリセット'};

async function setup(page,lang,populated,detached){
 await prepare(page,lang);
 await page.addInitScript(({lang,populated,detached,labels})=>{
  cfg.translator_engine='hymt';
  cfg.theme=['en','ja'].includes(lang)?'dark':'light';
  cfg.api_presets=populated?[{id:'saved',name:labels[lang]+' 1',provider:'openai',profile:{url:'https://api.openai.com/v1',model:'existing-model',vision:false,direct:false},has_key:true}]:[];
  const original=__TAURI__.core.invoke;
  __TAURI__.core.invoke=async(cmd,args)=>{
   if(cmd==='model_manager_view')return{category:'api',engine:'rapidocr',service:'openai',filter:'all'};
   if(cmd==='save_api_preset'){
    calls.push({cmd,args:structuredClone(args)});
    const saved=structuredClone(args.preset);
    saved.id=saved.id||'fixture-'+(cfg.api_presets.length+1);
    saved.has_key=Boolean(args.key)||Boolean(cfg.api_presets.find(p=>p.id===saved.id)?.has_key);
    cfg.api_presets=cfg.api_presets.filter(p=>p.id!==saved.id).concat(saved);
    if(args.select)cfg.translator_engine='preset:'+saved.id;
    return{id:saved.id,presets:structuredClone(cfg.api_presets)};
   }
   return original(cmd,args);
  };
 },{lang,populated,detached,labels});
}

async function choose(page,name,value){
 const select=page.locator('.manager-api select[name="'+name+'"]');
 const picker=select.locator('..');
 if(await picker.locator('.language-trigger').count()){
  await picker.locator('.language-trigger').click();
  await picker.locator('.language-option[data-value="'+value+'"]').click();
 }else await select.selectOption(value);
}

(async()=>{
 const browser=await chromium.launch({executablePath:'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',headless:true});
 const errors=[];let scenes=0;
 try{
  for(const lang of Object.keys(labels))for(const detached of [false,true])for(const populated of [false,true]){
   const page=await browser.newPage({viewport:{width:1050,height:760}});
   page.on('pageerror',e=>errors.push(String(e)));
   await setup(page,lang,populated,detached);
   await page.goto(root+(detached?'models.html':'index.html'));
   if(!detached){await page.click('#settings');await page.click('#tab-models');await page.click('#model-manager [data-category=api]');}
   await page.locator('.preset-editor').waitFor({state:'visible',timeout:5000});
   assert.equal(await page.locator('.manager-api [name=preset-name]').inputValue(),labels[lang]+' 1');
   assert.equal(await page.locator('.manager-api [data-preset=copy]').isEnabled(),populated);
   if(!populated){
    assert.equal(await page.locator('.preset-empty').isVisible(),true);
    await page.locator('.manager-api [name=model]').fill('first-model');
    await page.locator('.manager-api [name=key]').fill('fixture-key');
    await page.click('.manager-api [data-preset=save]');
    await page.waitForFunction(()=>cfg.api_presets.length===1&&!document.querySelector('.manager-api [data-preset=save]').disabled);
    assert.equal(await page.locator('.preset-sort-row').count(),1);
    assert.equal(await page.locator('.manager-api [name=key]').inputValue(),'');
    assert.equal(await page.evaluate(()=>cfg.translator_engine),'hymt');
   }
   await page.click('.manager-api [data-preset=add]');
   assert.equal(await page.locator('.manager-api [name=preset-name]').inputValue(),labels[lang]+' 2');
   assert.equal(await page.locator('.manager-api [name=model]').inputValue(),'');
   await choose(page,'service','openai-compatible');
   await page.locator('.manager-api [name=url]').fill('https://example.test/v1');
   await page.locator('.manager-api [name=model]').fill('vision-model');
   await choose(page,'mode','vision');
   await page.click('.manager-api [data-preset=use]');
   await page.waitForFunction(()=>cfg.api_presets.length===2&&!document.querySelector('.manager-api [data-preset=use]').disabled);
   const state=await page.evaluate(()=>({saved:cfg.api_presets.at(-1),engine:cfg.translator_engine,request:calls.filter(c=>c.cmd==='save_api_preset').at(-1).args}));
   assert.equal(state.saved.name,labels[lang]+' 2');
   assert.equal(state.saved.provider,'openai-compatible');
   assert.equal(state.saved.profile.url,'https://example.test/v1');
   assert.equal(state.saved.profile.vision,true);
   assert.equal(state.saved.profile.direct,false);
   assert.equal(state.engine,'preset:'+state.saved.id);
   assert.equal(state.request.select,true);
   assert.equal(await page.locator('.preset-sort-row').count(),2);
   await page.click('#model-manager [data-category=ocr]');
   await page.click('#model-manager [data-category=api]');
   await page.locator('.preset-editor').waitFor({state:'visible'});
   assert.equal(await page.locator('.manager-api [name=model]').inputValue(),'vision-model');
   if(lang==='zh'&&!populated&&!detached){fs.mkdirSync('test-results',{recursive:true});await page.screenshot({path:'test-results/api-presets-clean-install-zh.png'});}
   scenes++;await page.close();
  }
  assert.deepEqual(errors,[]);
  console.log('PASS: '+scenes+' API scenes: four languages, clean/existing presets, modal/detached, create/save/use, distinct default names and persisted forms.');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1});
