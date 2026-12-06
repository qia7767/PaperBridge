const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const {pathToFileURL}=require('node:url'),{chromium}=require('playwright-core'),{prepare}=require('./fixtures/mock-tauri.cjs');
const base=pathToFileURL(path.resolve(__dirname,'../web')+path.sep).href;
async function setup(page,lang='zh',theme='light'){
 await prepare(page,lang);await page.addInitScript(theme=>{
  cfg.theme=theme;const original=__TAURI__.core.invoke;
  __TAURI__.core.invoke=async(cmd,args)=>{
   if(cmd==='popup_style_action'&&args.action==='fonts'){calls.push({cmd,args});return{families:['Arial','Times New Roman','Microsoft YaHei UI','Yu Gothic','游明朝',...Array.from({length:1200},(_,i)=>'Test Font '+String(i).padStart(4,'0'))]};}
   if(cmd==='settings_window_view')return{page:'windows',values:{}};
   return original(cmd,args);
  };
 },theme);
}
async function ready(page){await page.waitForFunction(()=>document.querySelector('#popup-style-source-font option[value="Times New Roman"]'));}
async function font(page,side,text,key='Enter'){const input=page.locator('#popup-style-'+side+'-font-search');await input.fill(text);await input.press(key);return input;}
const value=(page,kind,side)=>page.evaluate(({kind,side})=>PaperBridgeToolbarSettings.values().result_styles[kind][side].font,{kind,side});
(async()=>{
 const browser=await chromium.launch({executablePath:'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',headless:true}),errors=[];
 try{
  const p=await browser.newPage({viewport:{width:1120,height:900}});p.on('pageerror',e=>errors.push(String(e)));await setup(p);await p.goto(base+'index.html');await p.click('#settings');await p.click('#tab-windows');await ready(p);
  const input=p.locator('#popup-style-source-font-search'),select=p.locator('#popup-style-source-font'),picker=select.locator('..');
  await input.fill('time');assert.equal(await value(p,'translation','source'),'');assert.equal(await picker.locator('[role=option]').first().textContent(),'Times New Roman');
  await input.press('Enter');assert.equal(await value(p,'translation','source'),'Times New Roman');assert.equal(await input.inputValue(),'Times New Roman');assert.equal(await input.getAttribute('aria-expanded'),'false');
  assert.match(await p.locator('.toolbar-preview-canvas').evaluate(e=>e.style.getPropertyValue('--source-font')),/Times New Roman/);
  const target=await font(p,'target','ari','Tab');assert.equal(await value(p,'translation','target'),'Arial');assert.equal(await target.evaluate(e=>document.activeElement===e),false,'Tab keeps normal focus navigation');
  await input.fill('Arial');await input.press('Escape');assert.equal(await value(p,'translation','source'),'Times New Roman');assert.equal(await p.locator('#settings-dialog').evaluate(e=>e.open),true);
  await input.fill('zzzzzzzzzzzz');assert.equal(await picker.locator('.font-no-match').isVisible(),true);await input.press('Tab');assert.equal(await value(p,'translation','source'),'Times New Roman');assert.equal(await input.inputValue(),'Times New Roman');
  await font(p,'source','arial');await font(p,'source','tmes new roman');assert.equal(await value(p,'translation','source'),'Times New Roman','A small typo can match an installed font');
  await input.fill('Test Font');await input.press('ArrowDown');await input.press('Enter');assert.equal(await value(p,'translation','source'),'Test Font 0001');
  await input.dispatchEvent('compositionstart');await input.fill('游');await input.press('Enter');assert.equal(await value(p,'translation','source'),'Test Font 0001','IME Enter must not commit the font');await input.dispatchEvent('compositionend');await input.press('Enter');assert.equal(await value(p,'translation','source'),'游明朝');
  await p.evaluate(()=>PaperBridgeToolbarSettings.setView({kind:'dynamic'}));await ready(p);assert.equal(await value(p,'dynamic','source'),'');await font(p,'source','yu');assert.equal(await value(p,'dynamic','source'),'Yu Gothic');
  await p.evaluate(()=>PaperBridgeToolbarSettings.setView({kind:'ocr_only'}));await ready(p);assert.equal(await value(p,'ocr_only','source'),'');await font(p,'target','time');assert.equal(await value(p,'ocr_only','target'),'Times New Roman');
  await p.evaluate(()=>PaperBridgeToolbarSettings.setView({kind:'translation'}));await ready(p);assert.equal(await value(p,'translation','source'),'游明朝');assert.equal(await value(p,'translation','target'),'Arial');
  assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='popup_style_action'&&c.args.action==='fonts').length),1,'Font inventory is cached');
  await p.locator('#popup-style-source-font').locator('..').locator('.font-toggle').click();assert.equal(await p.locator('.font-options:not([hidden]) [role=option]').count(),60,'Large font lists render the first batch only');assert.match(await p.locator('.font-options:not([hidden])').textContent(),/最近使用的字体/);
  await p.locator('.font-options:not([hidden])').evaluate(e=>e.scrollTop=e.scrollHeight);await p.waitForFunction(()=>document.querySelectorAll('.font-options:not([hidden]) [role=option]').length===120);await font(p,'source','Test Font 1199');assert.equal(await value(p,'translation','source'),'Test Font 1199','Fonts beyond the first batch remain searchable');
  const beforeUndo=await p.evaluate(()=>calls.filter(c=>c.cmd==='settings_history_action'&&c.args.action==='undo').length);await input.fill('time');await input.press('Control+z');assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='settings_history_action'&&c.args.action==='undo').length),beforeUndo,'Undo inside a search draft does not undo other settings');await input.press('Escape');
  await p.evaluate(()=>PaperBridgeSettingsHistory.settled());assert.ok(await p.evaluate(()=>JSON.parse(localStorage.getItem('fixture-settings-history')).windows.undo.some(step=>step.changes.some(c=>c.path.includes('font')))),'Committed font choices participate in settings undo');
  await p.reload();await p.click('#settings');await p.click('#tab-windows');await ready(p);await p.locator('#popup-style-source-font').locator('..').locator('.font-toggle').click();assert.match(await p.locator('.font-options:not([hidden])').textContent(),/最近使用的字体/,'Recents survive reopening the page');await p.close();
  for(const lang of ['zh','en','zht','ja'])for(const theme of ['light','dark']){
   const w=await browser.newPage({viewport:{width:1080,height:900}});w.on('pageerror',e=>errors.push(String(e)));await setup(w,lang,theme);await w.goto(base+'settings-windows.html');await ready(w);
   await font(w,'source','TIME','Tab');assert.equal(await value(w,'translation','source'),'Times New Roman');
   const edit=w.locator('#popup-style-target-font-search');await edit.fill('arial');assert.equal(await edit.getAttribute('aria-controls'),await w.locator('.font-options:not([hidden])').getAttribute('id'));await edit.press('ArrowDown');assert.ok(await edit.getAttribute('aria-activedescendant'));await edit.press('Enter');assert.equal(await value(w,'translation','target'),'Arial');
   await edit.fill('time');assert.equal(await edit.getAttribute('placeholder'),await w.evaluate(()=>PaperBridgeI18n.t('输入字体名称')));await edit.press('Escape');
   const source=w.locator('#popup-style-source-font').locator('..'),toggle=source.locator('.font-toggle');await toggle.click();
   const menu=w.locator('.font-options:not([hidden])'),box=await menu.boundingBox(),anchor=await source.locator('.font-combobox').boundingBox();assert.ok(box.x>=0&&box.x+box.width<=1080&&box.y>=0&&box.y+box.height<=900,'Dropdown stays inside the window');assert.ok(Math.abs(box.width-anchor.width)<1&&Math.abs(box.x-anchor.x)<1,'Dropdown matches the input width and left edge');
   await toggle.hover();assert.equal(await toggle.evaluate(e=>getComputedStyle(e).backgroundColor),'rgba(0, 0, 0, 0)','Arrow shares the input background');
   if(lang==='zh'){fs.mkdirSync('test-results',{recursive:true});await w.screenshot({path:'test-results/font-recents-'+theme+'.png'});}
   const remove=menu.locator('.font-recent-remove[data-font="Times New Roman"]');assert.equal(await remove.getAttribute('aria-label'),await w.evaluate(()=>PaperBridgeI18n.t('从最近使用中移除字体：{0}').replace('{0}','Times New Roman')));await remove.click();assert.equal(await value(w,'translation','source'),'Times New Roman','Removing a recent does not change the selected font');assert.equal(await menu.isVisible(),true);assert.equal(await menu.locator('.font-recent-remove[data-font="Times New Roman"]').count(),0);assert.equal(await menu.locator('.language-option[data-value="Times New Roman"]').count(),1,'Removed font remains in the full font list');
   await toggle.click();await toggle.click();assert.equal(await menu.locator('.font-recent-remove[data-font="Times New Roman"]').count(),0,'Current font must not be reinserted into recents');
   await menu.locator('.language-option[data-value="Times New Roman"]').click();await toggle.click();assert.equal(await menu.locator('.font-recent-remove[data-font="Times New Roman"]').count(),1,'Choosing the font adds it back to recents');
   while(await menu.locator('.font-recent-remove').count())await menu.locator('.font-recent-remove').first().click();assert.equal(await menu.locator('.language-group-heading').count(),1,'Empty recent groups disappear');assert.equal(await value(w,'translation','source'),'Times New Roman');
   await toggle.click();await w.reload();await ready(w);await w.locator('#popup-style-source-font').locator('..').locator('.font-toggle').click();assert.equal(await w.locator('.font-options:not([hidden]) .font-recent-remove').count(),0,'Recent removals persist across reloads');await w.close();
  }
  assert.deepEqual(errors,[]);console.log('PASS: editable fonts, keyboard/IME, preview/undo, popup isolation, removable persistent recents, bounded rendering, unified dropdown geometry and four-language light/dark windows');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1});
