const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const {pathToFileURL}=require('node:url'),{chromium}=require('playwright-core');
const {prepare}=require('./fixtures/mock-tauri.cjs');
const base=pathToFileURL(path.resolve(__dirname,'../web')+path.sep).href;
const output=path.resolve(__dirname,'../test-results');fs.mkdirSync(output,{recursive:true});
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.PLAYWRIGHT_BROWSER||'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',headless:true});const errors=[];
 try{
  const page=await browser.newPage({viewport:{width:1175,height:880}});page.on('pageerror',e=>errors.push(String(e)));await prepare(page,'zh');await page.goto(base+'index.html');await page.click('#settings');await page.click('#tab-windows');
  for(const theme of ['light','dark'])for(const kind of ['translation','ocr_only','dynamic']){
   await page.evaluate(({theme,kind})=>{PaperBridgeAppearance.apply({theme});PaperBridgeToolbarSettings.setView({kind,previewWidth:640})},{theme,kind});
   const opacity=page.locator('[data-control=drag] input[data-field=opacity]');
   const metrics=await opacity.evaluate(el=>{const css=getComputedStyle(el),canvas=document.createElement('canvas'),context=canvas.getContext('2d');context.font=css.font;return{value:el.value,space:el.getBoundingClientRect().width-parseFloat(css.borderLeftWidth)-parseFloat(css.borderRightWidth)-parseFloat(css.paddingLeft)-parseFloat(css.paddingRight),text:context.measureText(el.value).width}});
   const sizes=await page.locator('[data-control=drag] .number-control').evaluateAll(es=>es.map(e=>e.getBoundingClientRect().width));assert.ok(sizes.every(w=>w===64),JSON.stringify(sizes));assert.equal(await page.locator('[data-control=drag] .language-picker').evaluate(el=>el.getBoundingClientRect().width),72);
   assert.equal(metrics.value,'100');assert.ok(metrics.space>=metrics.text+2&&metrics.space-metrics.text<=13,JSON.stringify(metrics));
   const stepper=opacity.locator('..');
   assert.ok(await stepper.locator('[data-step="1"]').isVisible());assert.ok(await stepper.locator('[data-step="-1"]').isVisible());
   await stepper.locator('[data-step="-1"]').click();assert.equal(await opacity.inputValue(),'99');
   await stepper.locator('[data-step="1"]').click();assert.equal(await opacity.inputValue(),'100');
   const swatch=page.locator('[data-control=drag] input[type=color]:not([data-field=border])');await swatch.evaluate(el=>{el.value='#41397e';el.dispatchEvent(new Event('input',{bubbles:true}))});
   assert.equal(await swatch.inputValue(),'#41397e');await page.locator('[data-control=drag] .color-reset').first().click();
   const reset=await page.evaluate(()=>{const b=document.querySelector('.toolbar-preview-bar [data-toolbar-control=drag]');let color;for(let el=b;el;el=el.parentElement){const v=getComputedStyle(el).backgroundColor.match(/[\d.]+/g)?.map(Number);if(v&&v.length>=3&&(v[3]??1)>0){color='#'+v.slice(0,3).map(n=>Math.round(n).toString(16).padStart(2,'0')).join('');break}}return{swatch:document.querySelector('[data-control=drag] input[type=color]:not([data-field=border])').value,color,background:PaperBridgeToolbarSettings.values().result_toolbar[PaperBridgeToolbarSettings.view().kind].find(r=>r.id==='drag').background}});
   assert.equal(reset.background,null);assert.equal(reset.swatch,reset.color);
   assert.equal(await page.locator('.toolbar-preview-bar [data-toolbar-control=close]').count(),1);
   for(const width of [460,640,800]){
    await page.locator('#toolbar-preview-width').fill(String(width));await page.locator('#toolbar-preview-width').dispatchEvent('change');
    const overlaps=await page.locator('.toolbar-preview-bar').evaluate(bar=>{const close=bar.querySelector('[data-toolbar-control=close]'),r=close.getBoundingClientRect();return [...bar.querySelectorAll('[data-toolbar-control]:not([data-toolbar-control=close])')].filter(el=>{if(!el.getClientRects().length)return false;const b=el.getBoundingClientRect();return Math.min(r.right,b.right)-Math.max(r.left,b.left)>1&&Math.min(r.bottom,b.bottom)-Math.max(r.top,b.top)>1}).map(el=>el.dataset.toolbarControl)});
    assert.deepEqual(overlaps,[],kind+'/'+theme+'/'+width+' close overlaps');
    const centers=await page.locator('.toolbar-preview-bar').evaluate(bar=>['minimize','maximize','close'].map(id=>{const button=bar.querySelector('[data-toolbar-control='+id+']');const b=button.getBoundingClientRect(),s=button.querySelector('svg').getBoundingClientRect();return{id,dx:Math.abs((b.left+b.right-s.left-s.right)/2),dy:Math.abs((b.top+b.bottom-s.top-s.bottom)/2)}}));assert.ok(centers.every(v=>v.dx<.6&&v.dy<.6),JSON.stringify(centers));
   }
   await page.locator('#toolbar-preview-width').fill('1000');await page.locator('#toolbar-preview-width').dispatchEvent('change');
   const gaps=await page.locator('.toolbar-preview-bar').evaluate(bar=>{const ids=['minimize','maximize','close'],boxes=ids.map(id=>bar.querySelector('[data-toolbar-control='+id+']').getBoundingClientRect());return{a:boxes[1].left-boxes[0].right,b:boxes[2].left-boxes[1].right}});assert.ok(Math.abs(gaps.a-gaps.b)<.6,JSON.stringify(gaps));
   const otherGaps=await page.locator('.toolbar-flow').evaluate(flow=>{const boxes=[...flow.querySelectorAll(':scope>[data-toolbar-control]')].filter(e=>e.getClientRects().length).map(e=>({r:e.getBoundingClientRect(),align:e.dataset.toolbarAlign})).sort((a,b)=>a.r.top-b.r.top||a.r.left-b.r.left);return boxes.slice(1).map((b,i)=>({a:boxes[i],b})).filter(({a,b})=>Math.abs(a.r.top-b.r.top)<1&&a.align===b.align).map(({a,b})=>b.r.left-a.r.right)});assert.ok(otherGaps.every(g=>Math.abs(g-3)<.6),JSON.stringify(otherGaps));
   for(const side of ['source','target']){const group=page.locator('[data-preview-actions='+side+']');assert.equal((await group.textContent()).trim(),'');assert.equal(await group.locator('button>svg').count(),2);assert.ok(await group.locator('button').evaluateAll(es=>es.every(el=>getComputedStyle(el).backgroundColor==='rgba(0, 0, 0, 0)')))}
   await page.locator('#toolbar-preview-width').fill('640');await page.locator('#toolbar-preview-width').dispatchEvent('change');
   if(kind==='translation')await page.screenshot({path:path.join(output,'toolbar-details-'+theme+'.png')});
  }
  assert.equal(await page.locator('#settings-reset-page>svg.reset-icon').count(),1);
  const refreshes=await page.locator('.color-reset .reset-icon').evaluateAll(elements=>elements.map(e=>e.innerHTML));assert.ok(refreshes.every(s=>s===refreshes[0]));assert.notEqual(await page.evaluate(()=>PaperBridgeIcons.refresh),await page.evaluate(()=>PaperBridgeIcons.reset));
  assert.deepEqual(errors,[]);console.log('PASS: synchronized reset swatches in light/dark, readable 100 with always-visible working steppers, single nonoverlapping preview close at 460/640/800 widths, four vector card actions, shared reset icons.');
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exit(1)});
