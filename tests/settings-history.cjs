const assert=require('node:assert/strict'),path=require('node:path');
const {pathToFileURL}=require('node:url'),{chromium}=require('playwright-core'),{prepare}=require('./fixtures/mock-tauri.cjs');
const base=pathToFileURL(path.resolve(__dirname,'../web')+path.sep).href;
const row='[data-control=drag]',background=row+' input[type=color]:not([data-field=border])';
async function settled(p){await p.evaluate(()=>PaperBridgeSettingsHistory.settled())}
async function colors(p,selector,values){await p.locator(selector).evaluate((el,values)=>{el.focus();el.dispatchEvent(new PointerEvent('pointerdown',{bubbles:true}));for(const value of values){el.value=value;el.dispatchEvent(new Event('input',{bubbles:true}))}el.dispatchEvent(new Event('change',{bubbles:true}))},values);await settled(p)}
async function value(p,id='drag',kind='translation'){return p.evaluate(({id,kind})=>PaperBridgeToolbarSettings.values().result_toolbar[kind].find(r=>r.id===id).background,{id,kind})}
(async()=>{const browser=await chromium.launch({executablePath:'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',headless:true});try{
 const p=await browser.newPage({viewport:{width:1180,height:860}}),errors=[];p.on('pageerror',e=>errors.push(String(e)));await prepare(p,'zh');await p.goto(base+'index.html');await p.click('#settings');await p.click('#tab-windows');await settled(p);
 assert.ok(await p.locator('#settings-undo').isDisabled());assert.ok(await p.locator('#settings-redo').isDisabled());
 await colors(p,background,['#112233','#445566']);assert.equal(await value(p),'#445566');assert.equal(await p.evaluate(()=>JSON.parse(localStorage.getItem('fixture-settings-history')).windows.undo.length),1);
 await p.click('#settings-undo');await settled(p);assert.equal(await value(p),null);await p.waitForSelector(row+'.settings-history-flash');assert.notEqual(await p.locator(row+' [data-field=border]').inputValue(),'#000000');
 await p.keyboard.press('Control+y');await settled(p);assert.equal(await value(p),'#445566');
 await colors(p,row+' [data-field=border]',['#667788']);await p.locator(row+' [data-field=border-opacity]').fill('25');await settled(p);await p.keyboard.press('Control+z');await settled(p);assert.equal(await p.locator(row+' [data-field=border-opacity]').inputValue(),'100');assert.equal(await value(p),'#445566');await p.keyboard.press('Control+y');await settled(p);assert.equal(await p.locator(row+' [data-field=border-opacity]').inputValue(),'25');
 await p.click('#settings-undo');await settled(p);await colors(p,background,['#8899aa']);assert.ok(await p.locator('#settings-redo').isDisabled());
 await p.evaluate(()=>PaperBridgeToolbarSettings.setView({kind:'ocr_only'}));await colors(p,background,['#223344']);await p.click('#settings-undo');await settled(p);assert.equal(await value(p,'drag','ocr_only'),null);assert.equal(await value(p),'#8899aa');
 await p.evaluate(()=>PaperBridgeToolbarSettings.setView({kind:'translation'}));await p.click('#settings-save');await p.waitForFunction(()=>!document.querySelector('#settings-save').disabled);await p.click('#settings-cancel');await p.click('#settings');await p.click('#tab-windows');await settled(p);assert.ok(await p.locator('#settings-undo').isEnabled());
 await p.click('#tab-tools');await p.locator('#download-threads').fill('6');await p.locator('#download-threads').dispatchEvent('change');await settled(p);await p.click('#settings-undo');await settled(p);assert.equal(await p.locator('#download-threads').inputValue(),'4');await p.click('#settings-redo');await settled(p);assert.equal(await p.locator('#download-threads').inputValue(),'6');
 await p.reload();await p.click('#settings');await p.click('#tab-windows');await settled(p);assert.ok(await p.locator('#settings-undo').isEnabled());
 assert.deepEqual(errors,[]);console.log('PASS: color gestures merge into one undo step, Ctrl+Z/Y, row highlight, border/default colors, redo branching, per-kind restoration, save/close/reopen/webview reload retention, and other settings.');
}finally{await browser.close()}})().catch(e=>{console.error(e);process.exit(1)});
