const assert=require('node:assert/strict'),path=require('node:path');
const {pathToFileURL}=require('node:url'),{chromium}=require('playwright-core'),{prepare}=require('./fixtures/mock-tauri.cjs');
const base=pathToFileURL(path.resolve(__dirname,'../web/index.html')).href;
(async()=>{const browser=await chromium.launch({executablePath:'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',headless:true}),errors=[];try{
 for(const language of ['zh','en','zht','ja'])for(const pending of [false,true]){
  const p=await browser.newPage();p.on('pageerror',e=>errors.push(String(e)));await prepare(p,language);
  await p.addInitScript(pending=>{window.trayPending=pending;const old=__TAURI__.core.invoke;__TAURI__.core.invoke=async(cmd,args)=>{if(cmd==='tray_settings'){calls.push({cmd,args,dialogOpen:document.getElementById('settings-dialog').open});if(args.ready){trayPending=false;return true;}return trayPending;}return old(cmd,args);};},pending);
  await p.goto(base);await p.waitForFunction(()=>calls.some(c=>c.cmd==='tray_settings'&&!c.args.ready));
  if(!pending){assert.equal(await p.locator('#settings-dialog').evaluate(e=>e.open),false);await p.evaluate(()=>{trayPending=true;emit('open-settings',{});emit('open-settings',{});});}
  await p.waitForFunction(()=>calls.some(c=>c.cmd==='tray_settings'&&c.args.ready));
  assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='tray_settings'&&c.args.ready).length),1,'Concurrent tray requests share one opening');
  assert.equal(await p.evaluate(()=>calls.find(c=>c.cmd==='tray_settings'&&c.args.ready).dialogOpen),true,'Window is shown only after the settings dialog opens');
  await p.click('#tab-tools');await p.locator('#download-threads').fill('7');const reads=await p.evaluate(()=>calls.filter(c=>c.cmd==='get_settings').length);
  await p.evaluate(()=>{trayPending=true;emit('open-settings',{});});await p.waitForFunction(()=>calls.filter(c=>c.cmd==='tray_settings'&&c.args.ready).length===2);
  assert.equal(await p.locator('#download-threads').inputValue(),'7','Reopening from the tray preserves unsaved edits');assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='get_settings').length),reads,'An already-open dialog is not reloaded');
  await p.click('#settings-cancel');await p.evaluate(()=>{trayPending=true;emit('open-settings',{});});await p.waitForFunction(()=>calls.filter(c=>c.cmd==='tray_settings'&&c.args.ready).length===3);assert.equal(await p.locator('#settings-dialog').evaluate(e=>e.open),true);
  await p.close();
 }
 assert.deepEqual(errors,[]);console.log('PASS: four-language tray settings, cold-start pending request, open-before-show, duplicate requests and unsaved edits.');
}finally{await browser.close()}})().catch(e=>{console.error(e);process.exitCode=1});
