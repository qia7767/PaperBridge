// Native drag routing only: the OS move loop and desktop are never started.
const assert=require('node:assert/strict'),path=require('node:path');
const {pathToFileURL}=require('node:url'),{chromium}=require('playwright-core');
const {prepare}=require('./fixtures/mock-tauri.cjs');
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.PLAYWRIGHT_BROWSER||'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',headless:true});
 try{
  for(const language of ['zh','en','zht','ja']){
   const p=await browser.newPage({viewport:{width:800,height:500}});await prepare(p,language);
   await p.addInitScript(()=>{window.regionFrames=0;const raf=requestAnimationFrame;window.requestAnimationFrame=callback=>raf(time=>{regionFrames++;callback(time)});const invoke=__TAURI__.core.invoke;__TAURI__.core.invoke=(cmd,args)=>{if(cmd==='dynamic_region_action'){calls.push({cmd,args});return new Promise((resolve,reject)=>{window.finishDrag=resolve;window.failDrag=reject})}return invoke(cmd,args)}});
   await p.goto(pathToFileURL(path.resolve(__dirname,'../web/region.html')).href);await p.waitForSelector('#region>.capture-edge');
   assert.equal(await p.locator('#region>.capture-edge').count(),4);
   for(const [i,edge] of ['move','n','s','w','e','nw','ne','sw','se'].entries()){
    const box=await p.locator(edge==='move'?'#region':'[data-edge='+edge+']').boundingBox();
    await p.mouse.move(box.x+box.width/2,box.y+box.height/2);await p.mouse.down();
    await p.waitForFunction(count=>calls.filter(c=>c.cmd==='dynamic_region_action').length===count,i+1);
    assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='dynamic_region_action').at(-1).args.edge),edge);
    await p.evaluate(()=>{for(let n=0;n<600;n++)document.body.dispatchEvent(new PointerEvent('pointermove',{pointerId:1,buttons:1,screenX:n,screenY:n,bubbles:true}));document.body.dispatchEvent(new PointerEvent('pointerdown',{pointerId:1,button:0,bubbles:true}))});
    assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='dynamic_region_action').length),i+1,'An active native drag must not enqueue another operation');
    assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='drag_window').length),0,'No geometry IPC is sent on pointermove');
    await p.mouse.up();await p.evaluate(()=>finishDrag());
   }
   // A failed OS action must release the guard so another gesture can retry.
   await p.mouse.click(200,220);await p.evaluate(()=>failDrag(new Error('fixture native drag failure')));
   await p.mouse.click(260,220);await p.waitForFunction(()=>calls.filter(c=>c.cmd==='dynamic_region_action').length===11);await p.evaluate(()=>finishDrag());
   await p.mouse.move(320,260);await p.mouse.down();await p.evaluate(()=>finishDrag({tracking:true}));
   await p.evaluate(()=>{document.dispatchEvent(new PointerEvent('pointercancel',{pointerId:1,bubbles:true}));document.dispatchEvent(new PointerEvent('pointerup',{pointerId:1,bubbles:true}))});assert.equal(await p.evaluate(()=>regionGesture!==null),true,'The OS handoff must not stop the clock on synthetic WebView capture cancellation');
   const active=await p.evaluate(()=>regionFrames);await p.waitForTimeout(200);assert.ok(await p.evaluate(()=>regionFrames)-active>=4,'Native drag keeps the renderer clock active through stationary pauses');
   await p.evaluate(()=>emit('region-drag-ended',{gesture:'old-gesture'}));assert.equal(await p.evaluate(()=>regionGesture!==null),true,'A stale native end event cannot stop a new gesture');
   await p.evaluate(()=>emit('region-drag-ended',{gesture:regionGesture.id}));await p.mouse.up();await p.waitForTimeout(50);
   const stopped=await p.evaluate(()=>regionFrames);await p.waitForTimeout(100);assert.equal(await p.evaluate(()=>regionFrames),stopped,'Native release stops the frame clock');
   await p.close();
  }
  console.log('PASS: four-language region drag/resize routes once per gesture to the native OS action, no pointermove geometry IPC, no duplicate starts, failure retry and thin border surfaces.');
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
