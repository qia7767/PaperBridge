// Compare the mirror with the real textarea under reserved Windows scrollbars.
// No native windows, model loads or external services are used.
const assert=require('node:assert/strict'),path=require('node:path'),fs=require('node:fs');
const {pathToFileURL}=require('node:url'),{chromium}=require('playwright-core');
const {prepare}=require('./fixtures/mock-tauri.cjs');
const source='Panel (a) shows the least-action path, the black dashed curves mark the minimum-energy path derived from local minima on the PES, the orange curves show Langevin trajectories, and the red dashed line marks the scission line. Panels (b) and (c) show the heavy fragment mass and charge yields. Red solid curves denote results of the present calculation, open circles denote the GEF predictions (2025/V1.2), and filled circles denote the experimental data from Refs. [61,62]. All yields are plotted on a logarithmic scale.';
const target='最小作用量路径，黑色虚线曲线标记沿PES上局部极小变形得出的最小能量路径，橙色曲线显示朗之万轨迹，红色虚线标记断裂线。图(b)和(c)显示重碎片质量和电荷产额。红色实线曲线表示本计算结果，空心圆表示GEF预测（2025/V1.2），实心圆表示参考文献[61,62]中的实验数据。所有产额均以对数刻度绘制。';
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.PLAYWRIGHT_BROWSER||'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',headless:true,ignoreDefaultArgs:['--hide-scrollbars']});
 try{
  const p=await browser.newPage({viewport:{width:620,height:420},deviceScaleFactor:2});await prepare(p,'zh');
  await p.addInitScript(({source,target})=>{job.source=(source+'\n\n').repeat(20).trim();job.translated=(target+'\n\n').repeat(20).trim();job.window_options={scale:1.1,direction_locked:true,collapsed:false};cfg.sentence_highlight_color='#ff66cc';}, {source,target});
  await p.goto(pathToFileURL(path.resolve(__dirname,'../web/result.html')).href);await p.waitForFunction(()=>document.querySelector('#source-text').value.includes('All yields'));
  await p.waitForFunction(()=>!document.documentElement.hasAttribute('data-result-loading'));
  await p.evaluate(()=>{const styles=PaperBridgePopupStyle.defaults().translation;styles.immersive_scrollbars=true;styles.preset_priority=true;styles.source.font='Times New Roman';styles.target.font='Noto Serif SC';styles.source.size=styles.target.size=16;PaperBridgePopupStyle.apply(document.querySelector('.result-main'),styles)});
  await p.addStyleTag({content:'textarea{overflow-y:scroll!important}textarea::-webkit-scrollbar{display:block!important;width:17px!important;background:#fff}textarea::-webkit-scrollbar-thumb{background:#888;border-radius:8px}'});
  await p.evaluate(()=>document.fonts.ready);
  await p.evaluate(()=>{const e=document.querySelector('#source-text');e.setSelectionRange(e.value.lastIndexOf('All yields'),e.value.lastIndexOf('All yields'));e.dispatchEvent(new PointerEvent('pointerup',{button:0}));for(const e of document.querySelectorAll('textarea')){e.scrollTop=e.scrollHeight;e.dispatchEvent(new Event('scroll'));}});
  await p.evaluate(()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r))));
  const metrics=await p.locator('.sentence-editor').evaluateAll(es=>es.map(e=>{const m=e.previousElementSibling;return{id:e.id,width:e.getBoundingClientRect().width,client:e.clientWidth,scroll:e.scrollTop,height:e.scrollHeight,mirror:m.scrollHeight,mark:m.querySelector('mark')?.textContent}}));
  fs.mkdirSync('test-results',{recursive:true});await p.screenshot({path:'test-results/sentence-classic.png'});
  assert.equal(metrics[1].mark,'所有产额均以对数刻度绘制。');
  for(const m of metrics){assert.ok(m.client<m.width,'The test must reserve a real scrollbar');assert.ok(Math.abs(m.height-m.mirror)<=2,'Native textarea and highlight mirror must wrap identically: '+JSON.stringify(m));}
  // DevTools can inspect the browser-owned textarea text node without changing
  // the user's native selection. Compare its exact range with our painted mark.
  const cdp=await p.context().newCDPSession(p),doc=await cdp.send('DOM.getDocument',{depth:-1,pierce:true});let editor;
  function visit(n){if(n.nodeName==='TEXTAREA'&&n.attributes?.includes('translated-text'))editor=n.shadowRoots[0].children.at(-1);for(const child of n.children||[])visit(child)}visit(doc.root);
  const {object}=await cdp.send('DOM.resolveNode',{nodeId:editor.nodeId});
  async function checkRange(){
   const native=(await cdp.send('Runtime.callFunctionOn',{objectId:object.objectId,functionDeclaration:function(){const walker=document.createTreeWalker(this,NodeFilter.SHOW_TEXT);let text,node;while(node=walker.nextNode())if(node.data.includes('所有产额'))text=node;const r=document.createRange();r.setStart(text,text.data.lastIndexOf('所有产额'));r.setEnd(text,text.data.length);return [...r.getClientRects()].map(r=>[r.x,r.y,r.width,r.height]);}.toString(),returnByValue:true})).result.value;
   const mirror=await p.locator('#translated-text').evaluate(e=>[...e.previousElementSibling.querySelector('mark').getClientRects()].map(r=>[r.x,r.y,r.width,r.height]));
   assert.equal(native.length,mirror.length,'Native text and highlight must use the same line breaks');
   native.forEach((rect,i)=>rect.forEach((v,j)=>assert.ok(Math.abs(v-mirror[i][j])<.1,'Highlight must follow native glyph geometry: '+JSON.stringify({native,mirror}))));
  }
  await checkRange();
  // A preset/font change does not resize the textarea. Its mirror must still
  // remeasure immediately instead of keeping the old font's highlight rows.
  await p.waitForTimeout(200);
  await p.evaluate(()=>document.querySelector('.result-main').style.setProperty('--target-size','22px'));
  await p.evaluate(()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r))));
  const fonts=await p.locator('#translated-text').evaluate(e=>[getComputedStyle(e).fontSize,getComputedStyle(e.previousElementSibling).fontSize]);
  assert.equal(fonts[0],fonts[1],'Changing the popup preset/font must refresh the highlight mirror');
  for(const width of [619,623,625,800]){await p.setViewportSize({width,height:420});await p.evaluate(()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r))));await checkRange()}
  console.log('PASS: sentence range and mirror geometry with Windows scrollbars and CJK serif text.');
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
