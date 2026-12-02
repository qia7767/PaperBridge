// Save decisions must keep named presets and active styles independent.
const assert=require('node:assert/strict'),path=require('node:path'),fs=require('node:fs');
const {pathToFileURL}=require('node:url'),{chromium}=require('playwright-core'),{prepare}=require('./fixtures/mock-tauri.cjs');
const base=pathToFileURL(path.resolve(__dirname,'../web')+path.sep).href;
async function setup(p,lang){await prepare(p,lang);await p.addInitScript(()=>{
 const previous=__TAURI__.core.invoke;window.namedPreset='完全透明边框';
 __TAURI__.core.invoke=async(cmd,args)=>{
  if(cmd==='popup_style_action'&&['list','update'].includes(args.action)){
   calls.push({cmd,args});if(!window.styleBank){const styles=PaperBridgePopupStyle.defaults(),controls=PaperBridgeToolbar.defaults();cfg.result_styles=structuredClone(styles);cfg.result_toolbar=structuredClone(controls);window.styleBank={revision:0,presets:{translation:[{id:'named',name:namedPreset,style:styles.translation,controls:controls.translation}],ocr_only:[],dynamic:[]}}}
   if(args.action==='update'){Object.assign(styleBank.presets[args.kind].find(p=>p.id===args.value.id),structuredClone(args.value));styleBank.revision++}
   return structuredClone(styleBank);
  }
  if(cmd==='save_settings'){
   if(window.failSave){calls.push({cmd,args});throw 'fixture save failure'}
   const value=await previous(cmd,args);emit('settings-page-saved',{page:'windows',values:{result_styles:structuredClone(cfg.result_styles),result_toolbar:structuredClone(cfg.result_toolbar),result_toolbar_preview_widths:cfg.result_toolbar_preview_widths}});return value;
  }
  return previous(cmd,args);
 };
})}
async function pick(p){const wrapper=p.locator('#popup-preset-select').locator('..');await wrapper.locator('.language-trigger').click();await wrapper.locator('[data-value=named]').click()}
async function edit(p,color){await p.locator('[data-style-field="source.color"]').evaluate((e,color)=>{e.value=color;e.dispatchEvent(new Event('input',{bubbles:true}))},color)}
async function clearToasts(p){await p.evaluate(()=>document.querySelectorAll('.toast').forEach(t=>{t._cancelToastTimer?.();t.remove()}))}
async function save(p,choice){await clearToasts(p);await p.click('#settings-save');if(choice){await p.waitForSelector('.app-choice-dialog:modal');await p.locator('[data-choice='+choice+']').click()}await p.waitForFunction(()=>!document.getElementById('settings-save').disabled)}
(async()=>{const browser=await chromium.launch({executablePath:process.env.PLAYWRIGHT_BROWSER||'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',headless:true}),errors=[];try{
 for(const lang of ['zh','en','zht','ja']){
  const p=await browser.newPage({viewport:{width:1050,height:800}});p.on('pageerror',e=>errors.push(String(e)));await setup(p,lang);await p.goto(base+'index.html');await p.click('#settings');await p.click('#tab-windows');await p.waitForFunction(()=>!document.getElementById('popup-preset-select').disabled);await pick(p);await edit(p,'#112233');
  await p.click('#settings-save');await p.waitForSelector('.app-choice-dialog:modal');assert.deepEqual(await p.locator('.confirm-action-choices button').allTextContents(),await p.evaluate(()=>['仅更新预设','更新预设并应用','仅应用当前样式'].map(PaperBridgeI18n.t)));
  const hints=await p.locator('.confirm-action-choices button').evaluateAll(bs=>bs.map(b=>({title:b.title,description:b.getAttribute('aria-description')})));assert.ok(hints.every(h=>h.title&&h.title===h.description));if(lang==='en')assert.ok(hints.every(h=>!/[\u3400-\u9fff]/.test(h.title)));
  if(lang==='zh')for(const theme of ['light','dark']){await p.evaluate(theme=>PaperBridgeAppearance.apply({theme}),theme);await p.mouse.move(1,1);await p.locator('[data-choice=update_apply]').hover();await p.waitForSelector('.app-choice-dialog #app-tooltip:not([hidden])');const tip=await p.locator('#app-tooltip').evaluate(el=>{const s=getComputedStyle(el),r=el.getBoundingClientRect();return{text:el.textContent,bg:s.backgroundColor,radius:parseFloat(s.borderRadius),inside:r.left>=0&&r.right<=innerWidth&&r.top>=0&&r.bottom<=innerHeight}});assert.match(tip.text,/同时保存设置/);assert.ok(tip.radius>=7&&tip.inside);assert.equal(tip.bg,theme==='dark'?'rgb(37, 51, 72)':'rgb(248, 251, 255)');assert.equal(await p.locator('[data-choice=update_apply]').getAttribute('title'),null,'Native tooltip is suppressed while hovering');fs.mkdirSync('test-results',{recursive:true});await p.screenshot({path:'test-results/style-save-tooltip-'+theme+'.png'})}
  assert.match(await p.locator('.app-choice-dialog blockquote').textContent(),/完全透明边框/);assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='save_settings').length),0);await p.locator('.confirm-choice-close').click();await p.waitForFunction(()=>!document.getElementById('settings-save').disabled);assert.equal(await p.evaluate(()=>styleBank.presets.translation[0].style.source.color),'#243650');
  await save(p,'update');assert.equal(await p.evaluate(()=>styleBank.presets.translation[0].style.source.color),'#112233');assert.equal(await p.evaluate(()=>cfg.result_styles.translation.source.color),'#243650');assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='save_settings').length),0);
  await edit(p,'#334455');await save(p,'update_apply');assert.equal(await p.evaluate(()=>styleBank.presets.translation[0].style.source.color),'#334455');assert.equal(await p.evaluate(()=>cfg.result_styles.translation.source.color),'#334455');assert.equal(await p.locator('#popup-preset-select').inputValue(),'named','A save echo must retain the selected preset');
  await edit(p,'#556677');await save(p,'custom');assert.equal(await p.evaluate(()=>styleBank.presets.translation[0].style.source.color),'#334455');assert.equal(await p.evaluate(()=>cfg.result_styles.translation.source.color),'#556677');assert.equal(await p.locator('#popup-preset-select').inputValue(),'');
  await edit(p,'#778899');await save(p);assert.equal(await p.locator('.app-choice-dialog').count(),0);assert.equal(await p.evaluate(()=>cfg.result_styles.translation.source.color),'#778899');assert.equal(await p.evaluate(()=>styleBank.presets.translation[0].style.source.color),'#334455');
  await clearToasts(p);await pick(p);await edit(p,'#99aabb');const count=await p.evaluate(()=>calls.filter(c=>c.cmd==='save_settings').length);await p.click('#settings-save');await p.waitForSelector('.app-choice-dialog:modal');await p.keyboard.press('Escape');await p.waitForFunction(()=>!document.getElementById('settings-save').disabled);assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='save_settings').length),count);
  if(lang==='zh'){
   await p.evaluate(()=>window.failSave=true);await save(p,'update_apply');assert.match(await p.locator('#settings-message').textContent(),/预设已更新，但设置未保存/);assert.equal(await p.evaluate(()=>cfg.result_styles.translation.source.color),'#778899');await p.evaluate(()=>window.failSave=false);await save(p);assert.equal(await p.evaluate(()=>cfg.result_styles.translation.source.color),'#99aabb');
  }
  await p.close();
 }
 const p=await browser.newPage({viewport:{width:1050,height:800}});p.on('pageerror',e=>errors.push(String(e)));await setup(p,'zh');await p.goto(base+'settings-windows.html');await p.waitForFunction(()=>document.getElementById('settings-dialog').open&&!document.getElementById('popup-preset-select').disabled);await pick(p);await edit(p,'#123456');await save(p,'custom');const keys=await p.evaluate(()=>Object.keys(calls.findLast(c=>c.cmd==='save_settings').args.values).sort());assert.deepEqual(keys,['result_styles','result_toolbar','result_toolbar_preview_widths']);await p.close();
 assert.deepEqual(errors,[]);console.log('PASS: three explicit save actions, named-preset/active-style separation, custom edits without a prompt, X/Esc cancellation, save-echo selection, partial-failure recovery, detached scope and four-language hover descriptions.');
}finally{await browser.close()}})().catch(e=>{console.error(e);process.exitCode=1});
