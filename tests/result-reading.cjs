// Reading must stay stable while a replacement is pending. IPC is mocked.
const assert=require('node:assert/strict'),path=require('node:path');
const {pathToFileURL}=require('node:url'),{chromium}=require('playwright-core');
const {prepare}=require('./fixtures/mock-tauri.cjs');
const url=pathToFileURL(path.resolve(__dirname,'../web/result.html')).href;
async function open(browser,mode='text',language='zh'){
 const p=await browser.newPage();await prepare(p,language,mode);
 await p.addInitScript(()=>{
  job.source='The neutron has no electric charge.';job.translated=job.mode==='ocr_only'?'':'中子不带电荷。';
  window.translations=[];const original=__TAURI__.core.invoke;
  __TAURI__.core.invoke=(cmd,args)=>{
   if(cmd==='translate'){calls.push({cmd,args});return new Promise((resolve,reject)=>translations.push({resolve,reject}))}
   return original(cmd,args);
  };
 });await p.goto(url);await p.waitForSelector('body[data-result-mode]');return p;
}
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.PLAYWRIGHT_BROWSER||'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',headless:true});
 try{
  for(const language of ['zh','en','zht','ja']){
   const p=await open(browser,'text',language);
   for(const id of ['#source-text','#translated-text'])assert.equal(await p.locator(id).getAttribute('title'),null,'Reading should not open an instructional tooltip');
   await p.locator('#translated-text').hover();await p.waitForTimeout(500);assert.equal(await p.locator('#app-tooltip').isVisible(),false);
   await p.evaluate(()=>emit('result-settings',{sentence_highlight_enabled:true}));assert.equal(await p.locator('#translated-text').getAttribute('title'),null);
   await p.locator('#source-text').fill('The proton has a positive electric charge.');
   assert.equal(await p.locator('#translated-text').inputValue(),'中子不带电荷。');
   await p.locator('#retranslate').click();await p.waitForFunction(()=>translations.length===1);
   assert.equal(await p.locator('#translated-text').inputValue(),'中子不带电荷。');
   assert.equal(await p.locator('#translated-text').getAttribute('aria-busy'),'true');
   await p.evaluate(()=>translations[0].resolve('质子带正电荷。'));await p.waitForFunction(()=>document.querySelector('#translated-text').value==='质子带正电荷。');
   await p.locator('#source-text').fill('new source');await p.locator('#retranslate').click();await p.waitForFunction(()=>translations.length===2);
   await p.evaluate(()=>translations[1].reject(new Error('fixture translation failure')));await p.waitForFunction(()=>document.querySelector('#translated-text').getAttribute('aria-busy')==='false');
   assert.equal(await p.locator('#translated-text').inputValue(),'质子带正电荷。');
   // Explicit clear is still immediate and restores the empty-state placeholder.
   await p.locator('#clear-source').click();assert.equal(await p.locator('#translated-text').inputValue(),'');await p.close();
  }
  const ocr=await open(browser,'ocr');
  await ocr.evaluate(()=>emit('result-replace',{...job,source:'',translated:'',ocr_pending:true,pending:false,job_revision:1}));
  assert.equal(await ocr.locator('#source-text').inputValue(),'The neutron has no electric charge.');
  assert.equal(await ocr.locator('#translated-text').inputValue(),'中子不带电荷。');
  await ocr.evaluate(()=>emit('result-update',{id:job.id,source:'new recognized source',translated:'',ocr_pending:false,pending:true,job_revision:2}));await ocr.waitForFunction(()=>translations.length===1);
  assert.equal(await ocr.locator('#source-text').inputValue(),'new recognized source');assert.equal(await ocr.locator('#translated-text').inputValue(),'中子不带电荷。');
  await ocr.evaluate(()=>translations[0].resolve('新的识别译文'));await ocr.waitForFunction(()=>document.querySelector('#translated-text').value==='新的识别译文');await ocr.close();
  const live=await open(browser,'dynamic');
  await live.evaluate(()=>{
   document.querySelector('#translated-text').setSelectionRange(0,2);
   emit('dynamic-state',{id:job.id,phase:'正在识别',paused:true,interval:2000});
   emit('result-update',{id:job.id,source:'new live source',pending:true,ocr_pending:false,job_revision:1});
  });assert.equal(await live.locator('#translated-text').inputValue(),'中子不带电荷。');
  assert.deepEqual(await live.locator('#translated-text').evaluate(e=>[e.selectionStart,e.selectionEnd]),[0,2]);
  await live.evaluate(()=>emit('result-update',{id:job.id,source:'new live source',translated:'',pending:true,job_revision:2}));assert.equal(await live.locator('#translated-text').inputValue(),'中子不带电荷。');
  await live.evaluate(()=>emit('result-update',{id:job.id,source:'new live source',translated:'实时译文',pending:false,job_revision:3}));assert.equal(await live.locator('#translated-text').inputValue(),'实时译文');
  await live.evaluate(()=>emit('result-update',{id:job.id,source:'',translated:'',pending:false,job_revision:4}));assert.equal(await live.locator('#source-text').inputValue(),'');assert.equal(await live.locator('#translated-text').inputValue(),'');await live.close();
  const only=await open(browser,'ocr_only');await only.evaluate(()=>emit('result-replace',{...job,source:'',translated:'',ocr_pending:true,job_revision:1}));assert.equal(await only.locator('#source-text').inputValue(),'The neutron has no electric charge.');
  await only.evaluate(()=>emit('result-update',{id:job.id,source:'new OCR text',translated:'',ocr_pending:false,pending:false,job_revision:2}));assert.equal(await only.locator('#source-text').inputValue(),'new OCR text');await only.close();
  console.log('PASS: no editor help bubble; existing source/translation retained during editing, OCR, live updates and translation failures; success/explicit clear replace text; four languages.');
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
