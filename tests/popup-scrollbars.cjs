const assert=require('node:assert/strict'),path=require('node:path');
const {pathToFileURL}=require('node:url'),{chromium}=require('playwright-core'),{prepare}=require('./fixtures/mock-tauri.cjs');
const base=pathToFileURL(path.resolve(__dirname,'../web')+path.sep).href;
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.PLAYWRIGHT_BROWSER||'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',headless:true,ignoreDefaultArgs:['--hide-scrollbars']});
 try{
  for(const mode of ['text','ocr_only','dynamic']){
   const p=await browser.newPage({viewport:{width:650,height:400}});await prepare(p,'zh',mode);await p.addInitScript(()=>{job.source=('Long document text for scrolling.\n').repeat(150);job.translated=job.source;job.window_options={collapsed:false,immersive:false}});await p.goto(base+'result.html');await p.waitForFunction(()=>!document.documentElement.hasAttribute('data-result-loading'));
   const editor=p.locator(mode==='ocr_only'?'#source-text':'#translated-text');
   assert.equal(await editor.evaluate(e=>getComputedStyle(e).scrollbarWidth),'none');
   await editor.hover();await p.mouse.wheel(0,250);await p.waitForFunction(selector=>document.querySelector(selector).scrollTop>0,mode==='ocr_only'?'#source-text':'#translated-text');
   await p.click('#result-immersive');assert.equal(await editor.evaluate(e=>getComputedStyle(e).scrollbarWidth),'none');await p.click('#result-immersive');
   await p.evaluate(()=>{const styles=PaperBridgePopupStyle.defaults(),kind=PaperBridgeToolbar.mode(document.body.dataset.resultMode);Object.assign(styles[kind],{immersive_scrollbars:true,preset_priority:true,scrollbar_color:'#cc3366',scrollbar_opacity:50,scrollbar_track:'#abcdef',scrollbar_track_opacity:25,scrollbar_width:12,scrollbar_radius:6});emit('result-settings',{result_styles:styles})});
   const css=await editor.evaluate(e=>({width:getComputedStyle(e,'::-webkit-scrollbar').width,thumb:getComputedStyle(e,'::-webkit-scrollbar-thumb').backgroundColor,track:getComputedStyle(e,'::-webkit-scrollbar-track').backgroundColor,radius:getComputedStyle(e,'::-webkit-scrollbar-thumb').borderTopLeftRadius,buttons:getComputedStyle(e,'::-webkit-scrollbar-button').display}));
   assert.deepEqual(css,{width:'12px',thumb:'rgba(204, 51, 102, 0.5)',track:'rgba(171, 205, 239, 0.25)',radius:'6px',buttons:'none'});
   await p.click('#result-immersive');assert.equal(await editor.evaluate(e=>getComputedStyle(e,'::-webkit-scrollbar').width),'12px');await p.close();
  }
  for(const language of ['zh','en','zht','ja']){
   const p=await browser.newPage({viewport:{width:1200,height:850}});await prepare(p,language);await p.goto(base+'index.html');await p.click('#settings');await p.click('#tab-windows');await p.locator('#popup-style-scrollbars').check();
   const width=p.locator('[data-style-field=scrollbar_width]');await width.fill('12');await width.dispatchEvent('input');
   assert.equal(await p.evaluate(()=>PaperBridgeToolbarSettings.values().result_styles.translation.scrollbar_width),12);assert.equal(await p.evaluate(()=>PaperBridgeToolbarSettings.values().result_styles.dynamic.scrollbar_width),8);
   for(const kind of ['translation','ocr_only','dynamic']){
    await p.evaluate(kind=>PaperBridgeToolbarSettings.setView({kind}),kind);await p.locator('#popup-style-scrollbars').check();
    for(const immersive of [false,true]){
     await p.locator('#popup-style-immersive').setChecked(immersive);
     const sample=p.locator('.style-preview-source .style-preview-text');
     const metrics=await sample.evaluate(e=>({height:e.clientHeight,content:e.scrollHeight,width:getComputedStyle(e,'::-webkit-scrollbar').width}));
     assert.ok(metrics.content>metrics.height,kind+' preview must have actual overflow');assert.equal(metrics.width,kind==='translation'?'12px':'8px');
     await sample.hover();await p.mouse.wheel(0,80);await p.waitForFunction(()=>document.querySelector('.style-preview-source .style-preview-text').scrollTop>0);
     await sample.evaluate(e=>e.scrollTop=0);const box=await sample.boundingBox();const x=box.x+box.width-3;
     await p.mouse.move(x,box.y+6);await p.mouse.down();await p.mouse.move(x,box.y+box.height-5,{steps:6});await p.mouse.up();
     assert.ok(await sample.evaluate(e=>e.scrollTop>0),'Preview scrollbar thumb is draggable');
    }
    await p.locator('#popup-style-scrollbars').uncheck();assert.equal(await p.locator('.style-preview-scroll-sample').first().isVisible(),false);
   }
   await p.evaluate(()=>PaperBridgeToolbarSettings.setView({kind:'translation'}));await p.locator('#popup-style-scrollbars').check();
   await p.locator('#popup-style-export').click();const data=await p.evaluate(()=>calls.find(c=>c.cmd==='popup_style_action'&&c.args.action==='export').args.value.style);assert.equal(data.scrollbar_width,12);assert.equal(data.immersive_scrollbars,true);await p.close();
  }
  console.log('PASS: scrollbar toggle in normal/immersive modes for 3 popup types; real preview overflow, wheel scrolling and draggable thumbs; shared color/alpha/width/radius; independent settings and preset export in four languages.');
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
