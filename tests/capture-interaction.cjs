// Capture overlay regression and browser layout checks. IPC and the screen are
// fixtures; no desktop capture, OCR, model load or real window is started.
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const {pathToFileURL}=require('node:url'),{chromium}=require('playwright-core');
const {prepare}=require('./fixtures/mock-tauri.cjs');
const url=pathToFileURL(path.resolve(__dirname,'../web/capture.html')).href;
const output=path.resolve(__dirname,'../test-results');fs.mkdirSync(output,{recursive:true});
const tick=p=>p.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve))));
async function open(browser,config={},language='zh'){
 const p=await browser.newPage({viewport:{width:1200,height:800}});
 await prepare(p,language);await p.addInitScript(config=>{
  window.captureFrameCount=0;const raf=requestAnimationFrame;window.requestAnimationFrame=callback=>raf(time=>{captureFrameCount++;callback(time)});
  const original=__TAURI__.core.invoke;
  __TAURI__.core.invoke=async(cmd,args)=>{
   if(cmd==='get_capture')return{width:2400,height:1600,source:'en',target:'zh',mode:'translate',confirmation:'adjust',dim:true,dim_strength:60,capture_line_style:'dashdot',capture_line_width:2,...config};
   if(cmd==='submit_capture'&&window.rejectCapture){calls.push({cmd,args});throw new Error('fixture capture failure')}
   return original(cmd,args);
  };
 },config);
 p.on('pageerror',e=>{throw e});await p.goto(url);
 await p.waitForSelector('#selection .capture-outline',{state:'attached'});await tick(p);return p;
}
async function draw(p,x=100,y=230,width=500,height=200){await p.mouse.move(x,y);await p.mouse.down();await p.mouse.move(x+width,y+height,{steps:12});await p.mouse.up();await tick(p);}
async function bounds(p){const b=await p.locator('#selection').boundingBox();return b&&Object.fromEntries(['x','y','width','height'].map(k=>[k,Math.round(b[k]*100)/100]));}
async function fresh(p){await p.locator('.selection-actions [data-act=reset]').click();await draw(p);}
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.PLAYWRIGHT_BROWSER||'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',headless:true});
 try{
  const p=await open(browser,{capture_line_color:'#b1245a'});await draw(p);
  assert.equal(await p.locator('.capture-edge line').first().evaluate(e=>getComputedStyle(e).stroke),'rgb(177, 36, 90)');
  assert.equal(await p.locator('.selection-handle').first().evaluate(e=>getComputedStyle(e).borderTopColor),'rgb(177, 36, 90)');
  await p.evaluate(()=>emit('capture-style-changed',{capture_line_color:'#1a7453',capture_line_style:'dashdot',capture_line_width:2}));
  assert.equal(await p.locator('.capture-edge line').first().evaluate(e=>getComputedStyle(e).stroke),'rgb(26, 116, 83)');
  assert.deepEqual(await bounds(p),{x:100,y:230,width:500,height:200});
  assert.equal(await p.locator('.selection-size').textContent(),'1000 × 400');
  assert.equal(await p.locator('#selection').evaluate(e=>getComputedStyle(e).boxShadow),'none');
  assert.equal(await p.locator('.capture-shade>span').count(),4);
  const edges=await p.locator('#selection>.capture-edge').evaluateAll(es=>es.map(e=>{const r=e.getBoundingClientRect();return{width:r.width,height:r.height,stroke:e.firstElementChild.getAttribute('stroke-width'),dash:e.firstElementChild.getAttribute('stroke-dasharray')}}));
  assert.equal(edges.length,4);assert.ok(edges.every(e=>Math.min(e.width,e.height)===1&&e.stroke==='2'&&e.dash==='8 4 0.4 4'));
  assert.equal(await p.locator('#selection>.capture-outline rect').count(),0,'Resizing must not raster a full-area SVG rectangle');
  // Flat shade panels must cover only the outside, never the selected pixels.
  const panels=await p.locator('.capture-shade>span').evaluateAll(es=>es.map(e=>{const r=e.getBoundingClientRect();return{x:r.x,y:r.y,width:r.width,height:r.height}}));
  assert.deepEqual(panels,[{x:0,y:0,width:1200,height:230},{x:0,y:430,width:1200,height:370},{x:0,y:230,width:100,height:200},{x:600,y:230,width:600,height:200}]);
  assert.equal(await p.evaluate(()=>calls.filter(c=>['submit_capture','save_settings'].includes(c.cmd)).length),0);
  // Hold the same button, stop moving, then resume. Frames stay scheduled while
  // stationary without repainting the rectangle, and stop after release.
  await p.mouse.move(300,330);await p.mouse.down();await p.mouse.move(320,340);await tick(p);
  const idle=await p.evaluate(async()=>{const start=captureFrameCount;let writes=0;const observer=new MutationObserver(records=>writes+=records.length);observer.observe(document.querySelector('#selection'),{attributes:true,subtree:true,attributeFilter:['style']});await new Promise(resolve=>setTimeout(resolve,250));observer.disconnect();return{frames:captureFrameCount-start,writes}});
  assert.ok(idle.frames>=4,JSON.stringify(idle));assert.equal(idle.writes,0,'An idle held drag keeps only the clock running, without DOM writes');
  await p.mouse.move(340,350);await p.mouse.up();await tick(p);
  assert.deepEqual(await bounds(p),{x:140,y:250,width:500,height:200});
  const timing=await p.evaluate(()=>calls.filter(c=>c.cmd==='interaction_timing').at(-1).args.sample);assert.ok(timing.frames>=4);assert.ok(timing.resume_to_paint_ms.length>=2,'Initial and resumed motion are both timed');
  await p.waitForTimeout(80);const stopped=await p.evaluate(()=>captureFrameCount);await p.waitForTimeout(150);assert.ok(await p.evaluate(()=>captureFrameCount)-stopped<=1,'No permanent frame clock after mouse release');
  await fresh(p);
  // Measure a high-rate pointer burst while the action toolbar is visible.
  await p.mouse.move(300,330);await p.mouse.down();await tick(p);
  const cdp=await p.context().newCDPSession(p);await cdp.send('Performance.enable');
  const before=(await cdp.send('Performance.getMetrics')).metrics;
  const mutations=await p.evaluate(async()=>{
   let styles=0,texts=0;
   const observer=new MutationObserver(records=>{for(const r of records)if(r.target===document.querySelector('#selection'))styles++;else texts++});
   observer.observe(document.querySelector('#selection'),{attributes:true,attributeFilter:['style']});
   observer.observe(document.querySelector('.selection-size'),{childList:true,characterData:true,subtree:true});
   for(let i=0;i<600;i++)document.dispatchEvent(new PointerEvent('pointermove',{pointerId:1,clientX:300+i%250,clientY:330+i%100,bubbles:true,buttons:1}));
   await new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve)));observer.disconnect();return{styles,texts};
  });
  const after=(await cdp.send('Performance.getMetrics')).metrics,performance={events:600,...mutations};
  for(const name of ['LayoutCount','RecalcStyleCount','LayoutDuration','RecalcStyleDuration','ScriptDuration','TaskDuration'])performance[name]=after.find(v=>v.name===name).value-before.find(v=>v.name===name).value;
  assert.ok(performance.LayoutCount<=3,JSON.stringify(performance));
  assert.ok(mutations.styles<=2,'Moving must be a single composited transform per frame');
  assert.equal(mutations.texts,0,'Moving a rectangle must not rewrite its unchanged size text');
  fs.writeFileSync(path.join(output,'capture-drag-performance.json'),JSON.stringify(performance,null,2));
  // A release that arrives before the scheduled frame must keep its final point.
  await p.evaluate(()=>{
   document.dispatchEvent(new PointerEvent('pointermove',{pointerId:1,clientX:400,clientY:400,bubbles:true,buttons:1}));
   document.dispatchEvent(new PointerEvent('pointerup',{pointerId:1,clientX:520,clientY:460,bubbles:true,button:0}));
  });await p.mouse.up();await tick(p);
  assert.deepEqual(await bounds(p),{x:320,y:360,width:500,height:200});
  // Every resize handle keeps the opposite edge anchored.
  for(const edge of ['n','s','w','e','nw','ne','sw','se']){
   await fresh(p);const h=await p.locator('.handle-'+edge).boundingBox(),x=h.x+h.width/2,y=h.y+h.height/2;
   await p.mouse.move(x,y);await p.mouse.down();await p.mouse.move(x+40,y+30,{steps:5});await p.mouse.up();await tick(p);
   const expected={x:100+(edge.includes('w')?40:0),y:230+(edge.includes('n')?30:0),width:500+(edge.includes('e')?40:edge.includes('w')?-40:0),height:200+(edge.includes('s')?30:edge.includes('n')?-30:0)};
   assert.deepEqual(await bounds(p),expected,edge);
  }
  // Clamping and keyboard nudge remain in CSS pixels; submission uses screen pixels.
  await fresh(p);await p.mouse.move(300,330);await p.mouse.down();await p.mouse.move(0,0);await p.mouse.up();await tick(p);
  assert.deepEqual(await bounds(p),{x:0,y:0,width:500,height:200});
  await p.keyboard.press('Shift+ArrowRight');await p.keyboard.press('ArrowDown');await tick(p);
  assert.deepEqual(await bounds(p),{x:10,y:1,width:500,height:200});
  // An interrupted gesture restores the prior selection and drops queued work.
  await fresh(p);await p.mouse.move(300,330);await p.mouse.down();
  await p.evaluate(()=>{document.dispatchEvent(new PointerEvent('pointermove',{pointerId:1,clientX:900,clientY:700,bubbles:true,buttons:1}));document.dispatchEvent(new PointerEvent('pointercancel',{pointerId:1,bubbles:true}))});
  await p.mouse.up();await tick(p);assert.deepEqual(await bounds(p),{x:100,y:230,width:500,height:200});
  await p.mouse.move(300,330);await p.mouse.down();
  await p.evaluate(()=>{document.dispatchEvent(new PointerEvent('pointermove',{pointerId:1,clientX:900,clientY:700,bubbles:true,buttons:1}));document.querySelector('[data-act=reset]').click()});
  await p.mouse.up();await tick(p);assert.equal(await p.locator('#selection').isHidden(),true);
  assert.equal(await p.locator('.capture-shade').isHidden(),true);
  // Tiny accidental clicks must not submit OCR.
  await p.mouse.click(100,230);await tick(p);assert.equal(await p.locator('#selection').isHidden(),true);
  assert.equal(await p.evaluate(()=>calls.filter(c=>c.cmd==='submit_capture').length),0);
  await draw(p,650,550,-400,-150);assert.deepEqual(await bounds(p),{x:250,y:400,width:400,height:150});
  await p.screenshot({path:path.join(output,'capture-adjust-selection.png')});
  await p.keyboard.press('Enter');
  assert.deepEqual(await p.evaluate(()=>calls.find(c=>c.cmd==='submit_capture').args),{x:500,y:800,width:800,height:300,source:'en',target:'zh'});await p.close();
  for(const mode of ['translate','dynamic','copy']){
   const q=await open(browser,{mode,confirmation:'instant'});await draw(q);
   assert.equal(await q.evaluate(()=>calls.filter(c=>c.cmd==='submit_capture').length),1,mode);
   assert.deepEqual(await q.evaluate(()=>calls.find(c=>c.cmd==='submit_capture').args),{x:200,y:460,width:1000,height:400,source:'en',target:'zh'});await q.close();
  }
  for(const language of ['zh','en','zht','ja']){
   const q=await open(browser,{},language);await draw(q,950,610,230,170);
   const box=await q.locator('.selection-actions').boundingBox();assert.ok(box.x>=8&&box.y>=8&&box.x+box.width<=1192&&box.y+box.height<=792);
   await q.evaluate(()=>window.rejectCapture=true);await q.locator('[data-act=confirm]').click();await q.waitForFunction(()=>document.querySelector('#capture-message').textContent.includes('fixture capture failure'));
   assert.equal(await q.locator('#selection').isVisible(),true);assert.equal(await q.locator('.capture-shade').isVisible(),true);
   await q.keyboard.press('Escape');assert.equal(await q.evaluate(()=>calls.filter(c=>c.cmd==='cancel_capture').length),1);await q.close();
  }
  console.log('PASS: capture drawing, all resize handles, dragging, release precision, DPI mapping, interrupted gestures, masks, four-language toolbar bounds and batched layout. '+JSON.stringify(performance));
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
