const assert=require('node:assert/strict'),path=require('node:path');
const {pathToFileURL}=require('node:url'),{chromium}=require('playwright-core'),{prepare}=require('./fixtures/mock-tauri.cjs');
const base=pathToFileURL(path.resolve(__dirname,'../web')+path.sep).href;
async function selectSentence(p,id){await p.locator(id).evaluate(e=>{e.setSelectionRange(0,0);e.dispatchEvent(new PointerEvent('pointerup',{button:0}))})}
(async()=>{
 const browser=await chromium.launch({executablePath:'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',headless:true}),errors=[];
 try{
  for(const lang of ['zh','en','zht','ja']){
   const p=await browser.newPage({viewport:{width:1180,height:850}});p.on('pageerror',e=>errors.push(String(e)));await prepare(p,lang);await p.addInitScript(()=>{cfg.sentence_highlight_enabled=false;cfg.sentence_highlight_color='#ee55aa';cfg.result_styles={translation:{},ocr_only:{},dynamic:{}}});await p.goto(base+'index.html');await p.click('#settings');await p.click('#tab-windows');
   for(const [kind,color] of [['translation','#aa5500'],['ocr_only','#00aa88'],['dynamic','#3344ff']]){
    await p.evaluate(kind=>PaperBridgeToolbarSettings.setView({kind}),kind);assert.equal(await p.locator('#popup-style-sentence-highlight').isChecked(),false);assert.equal(await p.locator('#popup-style-sentence-color').inputValue(),'#ee55aa');
    await p.locator('#popup-style-sentence-highlight').check();await p.locator('#popup-style-sentence-color').evaluate((e,color)=>{e.value=color;e.dispatchEvent(new Event('input',{bubbles:true}))},color);
    const preview=await p.locator('.sentence-preview-match').first().evaluate(e=>getComputedStyle(e).backgroundColor);assert.notEqual(preview,'rgba(0, 0, 0, 0)');
    await p.locator('#popup-style-export').click();const exported=await p.evaluate(()=>calls.filter(c=>c.cmd==='popup_style_action'&&c.args.action==='export').at(-1).args.value.style);assert.equal(exported.sentence_highlight_color,color);assert.equal(exported.sentence_highlight_enabled,true);
   }
   await p.evaluate(()=>PaperBridgeToolbarSettings.setView({kind:'translation'}));assert.equal(await p.locator('#popup-style-sentence-color').inputValue(),'#aa5500');
   await p.locator('#popup-style-sentence-highlight').uncheck();await p.evaluate(()=>PaperBridgeSettingsHistory.settled());await p.click('#settings-undo');await p.evaluate(()=>PaperBridgeSettingsHistory.settled());assert.equal(await p.locator('#popup-style-sentence-highlight').isChecked(),true);
   await p.click('#settings-save');await p.waitForFunction(()=>!document.getElementById('settings-save').disabled);assert.equal(await p.evaluate(()=>cfg.sentence_highlight_enabled),false);assert.equal(await p.evaluate(()=>cfg.sentence_highlight_color),'#ee55aa');
   assert.deepEqual(await p.evaluate(()=>Object.fromEntries(Object.entries(cfg.result_styles).map(([k,s])=>[k,s.sentence_highlight_color]))),{translation:'#aa5500',ocr_only:'#00aa88',dynamic:'#3344ff'});await p.close();
  }
  for(const mode of ['text','dynamic','ocr_only']){
   const p=await browser.newPage({viewport:{width:720,height:430}});p.on('pageerror',e=>errors.push(String(e)));await prepare(p,'zh',mode);await p.addInitScript(()=>{job.source='First sentence. Second sentence.';job.translated=job.mode==='ocr_only'?'':'第一句话。第二句话。';cfg.sentence_highlight_color='#ee55aa';cfg.result_styles={translation:{sentence_highlight_enabled:true,sentence_highlight_color:'#00aa88'},dynamic:{sentence_highlight_enabled:false,sentence_highlight_color:'#3344ff'},ocr_only:{sentence_highlight_enabled:true,sentence_highlight_color:'#aa5500'}}});await p.goto(base+'result.html');await p.waitForFunction(()=>!document.documentElement.hasAttribute('data-result-loading'));await selectSentence(p,'#source-text');
   assert.equal(await p.locator('.sentence-match').count(),mode==='dynamic'?0:mode==='ocr_only'?1:2);
   await p.evaluate(()=>emit('result-settings',{sentence_highlight_enabled:false,sentence_highlight_color:'#ffffff'}));await selectSentence(p,'#source-text');assert.equal(await p.locator('.sentence-match').count(),mode==='dynamic'?0:mode==='ocr_only'?1:2,'Main-window preferences cannot override a popup style');
   await p.evaluate(()=>{const styles=PaperBridgePopupStyle.fromSettings(cfg);for(const s of Object.values(styles)){s.sentence_highlight_enabled=false;s.sentence_highlight_color='#223344'}emit('result-settings',{result_styles:styles})});assert.equal(await p.locator('.sentence-match').count(),0,'Disabling a preset clears existing highlights immediately');await p.close();
  }
  assert.deepEqual(errors,[]);console.log('PASS: legacy preference migration, three independent popup highlights, preset export, preview color, undo, scoped saving and live updates in four languages; standalone OCR sentence highlighting.');
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
