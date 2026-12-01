const assert=require('node:assert/strict'),fs=require('node:fs');
const {chromium}=require('playwright-core');
const {prepare}=require('./fixtures/mock-tauri.cjs');
const path=require('node:path'),{pathToFileURL}=require('node:url');
const output=path.join(__dirname,'../test-results');fs.mkdirSync(output,{recursive:true});
async function pickValue(p,id,value){const box=p.locator(id).locator('..');await box.locator('.language-trigger').click();await box.locator('.language-option').filter({has:p.locator('span')}).first().waitFor();await box.locator('.language-option[data-value="'+value+'"]').click()}
const base=pathToFileURL(path.resolve(__dirname,'../web')+path.sep).href;
const report={screens:[],errors:[]};
async function inspect(page,name,lang){
 await page.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve))));
 const result=await page.evaluate(()=>{
  const ignore='[data-i18n-ignore],script,style,pre,code,textarea,#output:not(.empty),#status-engine,.preset-item strong,.history-item p,option[value^="preset:"]';
  const found=[],labels=[];
  for(const el of document.querySelectorAll('body *')){
   if(el.closest(ignore))continue;
   for(const name of ['title','aria-label','placeholder','alt','label']){
    if(el.id==='engine'&&el.value?.startsWith('preset:')&&document.body.dataset.resultMode!=='ocr_only')continue;
    const value=el.getAttribute(name);if(!value)continue;
    labels.push({element:el.id||el.tagName,attribute:name,value});
    if(/\p{Script=Han}/u.test(value))found.push({element:el.id||el.tagName,attribute:name,value});
   }
  }
  const textNodes=[];const walker=document.createTreeWalker(document.body,NodeFilter.SHOW_TEXT);let node;
  while(node=walker.nextNode()){const el=node.parentElement;if(!el||el.closest(ignore)||!el.getClientRects().length)continue;const text=node.nodeValue.trim();if(!text||/^[A-Z]:[\\/]/i.test(text))continue;if(/\p{Script=Han}/u.test(text))textNodes.push({element:el.id||el.tagName,text});}
  return {found,labels,textNodes,overflow:document.documentElement.scrollWidth>innerWidth};
 });
 report.screens.push({name,lang,...result});
 if(lang==='en'){assert.deepEqual(result.found,[],name+' has untranslated attributes');assert.deepEqual(result.textNodes,[],name+' has untranslated labels');}
 assert.equal(result.overflow,false,name+' overflows');
}
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.PLAYWRIGHT_BROWSER||'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',headless:true});
 try{
  for(const lang of ['en','zht','ja']){
   const p=await browser.newPage({viewport:{width:1000,height:720}});p.on('pageerror',e=>report.errors.push(String(e)));await prepare(p,lang);
   await p.goto(base+'index.html');await p.click('#settings');
   for(const tab of ['general','providers','shortcuts','dynamic','terms','windows','tools']){
    await p.click('#tab-'+tab);await inspect(p,'settings/'+tab,lang);
    if(tab==='providers'){
     await pickValue(p,'#provider-select','hymt');
     for(const state of ['unloaded','loading','loaded']){
      await p.evaluate(state=>{liveModelStates={hymt:state,ocr:state};renderModelControls();},state);
      await inspect(p,'settings/models-'+state,lang);
     }
    }
    if(tab==='dynamic'){await p.click('#dynamic-help');await inspect(p,'settings/live-help',lang);await p.locator('.toast-close').click();await p.locator('.toast').waitFor({state:'detached'});}
    if(tab==='tools')await p.screenshot({path:output+'/review-settings-'+lang+'.png'});
   }
   await p.click('#tab-models');await p.waitForSelector('.manager-categories');
   for(const category of ['ocr','translation','api']){await p.click('[data-category='+category+']');await inspect(p,'models/'+category,lang);}
   await p.close();
   for(const mode of ['text','ocr_only','dynamic']){
    const w=await browser.newPage({viewport:{width:800,height:420}});w.on('pageerror',e=>report.errors.push(String(e)));await prepare(w,lang,mode);await w.goto(base+'result.html');await w.waitForSelector('body[data-result-mode]');
    await inspect(w,'popup/'+mode,lang);
    if(mode==='text'){
     await w.click('#toggle-source');await w.click('#pin');await inspect(w,'popup/hidden-unpinned',lang);
     assert.equal(await w.locator('#source-text').inputValue(),'保存');assert.equal(await w.locator('#translated-text').inputValue(),'取消');
    }
    if(mode==='dynamic'){
     await w.evaluate(()=>emit('dynamic-state',{id:job.id,paused:false,region_visible:true,interval:1700}));await inspect(w,'popup/live-running',lang);
     await w.screenshot({path:output+'/review-popup-'+lang+'.png'});
    }
    await w.close();
   }
   for(const file of ['capture.html','region.html','documents.html','diagnostics.html']){
    const w=await browser.newPage({viewport:{width:1000,height:650}});w.on('pageerror',e=>report.errors.push(String(e)));await prepare(w,lang);await w.goto(base+file);await w.waitForFunction(()=>window.PaperBridgeI18n?.language===cfg.interface_language);await inspect(w,file,lang);await w.close();
   }
  }
  assert.deepEqual(report.errors,[]);
  console.log('PASS: '+report.screens.length+' localized page/control states, including tooltips and accessible labels; no English fallback Chinese or horizontal overflow.');
 }finally{
  fs.writeFileSync(output+'/localization-audit-report.json',JSON.stringify(report,null,2));
  await browser.close();
 }
})().catch(e=>{console.error(e);process.exit(1)});
