const invoke=window.__TAURI__.core.invoke,$=id=>document.getElementById(id);
const source=$('capture-source'),target=$('capture-target'),selection=$('selection'),message=$('capture-message');
let data=null,rect=null,drag=null,busy=false,frame=0,pendingPoint=null,painted=null,paintRequested=false,gestureTiming=null;
let viewportWidth=innerWidth,viewportHeight=innerHeight,actionWidth=222,actionHeight=40;
const actions=document.createElement('div');actions.className='selection-actions';actions.hidden=true;actions.innerHTML='<span class="selection-size"></span><button data-act="reset" title="重新选择区域" aria-label="重新选择区域">'+window.PaperBridgeIcons.reset+'</button><button data-act="cancel" title="取消截图（Esc）" aria-label="取消截图">'+window.PaperBridgeIcons.close+'</button><button data-act="confirm" class="confirm-selection" title="确认截图（Enter）" aria-label="确认截图">'+window.PaperBridgeIcons.check+'</button>';document.body.append(actions);
const sizeLabel=actions.querySelector('.selection-size');sizeLabel.setAttribute('data-i18n-ignore','');
// Four flat, composited panels avoid repainting a 20,000-pixel spread shadow.
const shade=document.createElement('div');shade.className='capture-shade';shade.hidden=true;shade.setAttribute('aria-hidden','true');shade.setAttribute('data-i18n-ignore','');
const shadePanels=Array.from({length:4},()=>{const panel=document.createElement('span');shade.append(panel);return panel});document.body.insertBefore(shade,selection);
selection.setAttribute('data-i18n-ignore','');
for(const edge of ['n','s','w','e','nw','ne','sw','se']){const handle=document.createElement('span');handle.className='selection-handle handle-'+edge;handle.dataset.edge=edge;selection.append(handle);}
for(const select of[source,target])for(const l of PAPERBRIDGE_LANGUAGES)select.append(new Option(l.name,l.code));
function cancelFrame(){if(frame)cancelAnimationFrame(frame);frame=0;pendingPoint=null;paintRequested=false;}
function releaseDrag(){const previous=drag;drag=null;cancelFrame();gestureTiming?.end();gestureTiming=null;if(previous&&selection.hasPointerCapture(previous.pointerId))selection.releasePointerCapture(previous.pointerId);return previous;}
function cancel(){releaseDrag();invoke('cancel_capture').catch(e=>message.textContent=String(e))}
function reset(){releaseDrag();rect=null;painted=null;selection.hidden=true;shade.hidden=true;actions.hidden=true;selection.classList.remove('editable');document.body.classList.remove('selecting');message.textContent='拖动选择截图区域';}
function transform(element,x,y,width,height){const value=(element===selection?`translate(${x}px,${y}px)`:`translate3d(${x}px,${y}px,0)`)+(width===undefined?'':` scale(${width},${height})`);if(element.style.transform!==value)element.style.transform=value;}
function paint(){
 if(!rect)return;
 selection.hidden=false;shade.hidden=false;
 if(!document.body.classList.contains('selecting'))document.body.classList.add('selecting');
 transform(selection,rect.x,rect.y);
 if(painted?.width!==rect.width)selection.style.width=rect.width+'px';
 if(painted?.height!==rect.height)selection.style.height=rect.height+'px';
 painted={...rect};
 const right=rect.x+rect.width,bottom=rect.y+rect.height;
 transform(shadePanels[0],0,0,viewportWidth,rect.y);
 transform(shadePanels[1],0,bottom,viewportWidth,Math.max(0,viewportHeight-bottom));
 transform(shadePanels[2],0,rect.y,rect.x,rect.height);
 transform(shadePanels[3],right,rect.y,Math.max(0,viewportWidth-right),rect.height);
 if(!actions.hidden){
  const size=Math.round(rect.width*data.width/viewportWidth)+' × '+Math.round(rect.height*data.height/viewportHeight);
  if(sizeLabel.textContent!==size)sizeLabel.textContent=size;
  const left=Math.max(8,Math.min(viewportWidth-actionWidth-8,right-actionWidth));
  let top=bottom+10;if(top+actionHeight>viewportHeight-8)top=rect.y-actionHeight-10;
  if(top<8)top=Math.max(8,Math.min(viewportHeight-actionHeight-8,rect.y+8));
  transform(actions,left,top);
 }
}
function updatePoint(x,y){
 if(!drag)return;
 x=Math.max(0,Math.min(viewportWidth,x));y=Math.max(0,Math.min(viewportHeight,y));const old=drag.old;
 if(drag.kind==='draw')rect={x:Math.min(drag.x,x),y:Math.min(drag.y,y),width:Math.abs(x-drag.x),height:Math.abs(y-drag.y)};
 else if(drag.kind==='move')rect={...old,x:Math.max(0,Math.min(viewportWidth-old.width,old.x+x-drag.x)),y:Math.max(0,Math.min(viewportHeight-old.height,old.y+y-drag.y))};
 else{
  let left=old.x,top=old.y,right=old.x+old.width,bottom=old.y+old.height;
  if(drag.edge.includes('w'))left=Math.min(right-8,Math.max(0,old.x+x-drag.x));
  if(drag.edge.includes('e'))right=Math.max(left+8,Math.min(viewportWidth,old.x+old.width+x-drag.x));
  if(drag.edge.includes('n'))top=Math.min(bottom-8,Math.max(0,old.y+y-drag.y));
  if(drag.edge.includes('s'))bottom=Math.max(top+8,Math.min(viewportHeight,old.y+old.height+y-drag.y));
  rect={x:left,y:top,width:right-left,height:bottom-top};
 }
}
// Keep the frame clock alive for the entire held-button gesture, including
// pauses. Idle ticks do no DOM work; resuming motion uses an already queued frame.
function ensureFrame(){if(!frame)frame=requestAnimationFrame(renderFrame);}
function renderFrame(now){frame=0;const point=pendingPoint,dirty=paintRequested;pendingPoint=null;paintRequested=false;if(point)updatePoint(point.x,point.y);if(point||dirty)paint();gestureTiming?.frame(now,!!point);if(drag)ensureFrame();}
function schedulePaint(){paintRequested=true;ensureFrame();}
new ResizeObserver(entries=>{const entry=entries[0],box=entry.borderBoxSize?.[0];if(!box||box.inlineSize<=0||box.blockSize<=0)return;if(actionWidth!==box.inlineSize||actionHeight!==box.blockSize){actionWidth=box.inlineSize;actionHeight=box.blockSize;if(rect&&!actions.hidden)schedulePaint()}}).observe(actions);
async function confirm(){if(busy||!rect||drag)return;if(rect.width<8||rect.height<8||rect.width*rect.height<180){reset();return;}const chosen={...rect};cancelFrame();busy=true;selection.hidden=true;shade.hidden=true;actions.hidden=true;document.body.classList.remove('selecting');document.body.classList.add('busy');message.textContent=data.mode==='dynamic'?'正在启动实时翻译…':'正在识别…';const sx=data.width/viewportWidth,sy=data.height/viewportHeight;try{await invoke('submit_capture',{x:Math.max(0,Math.floor(chosen.x*sx)),y:Math.max(0,Math.floor(chosen.y*sy)),width:Math.min(data.width-Math.floor(chosen.x*sx),Math.floor(chosen.width*sx)),height:Math.min(data.height-Math.floor(chosen.y*sy),Math.floor(chosen.height*sy)),source:source.value,target:target.value})}catch(e){message.textContent=String(e);busy=false;document.body.classList.remove('busy');if(data.confirmation==='adjust'){actions.hidden=false;paint()}}}
$('cancel').onclick=cancel;actions.querySelector('[data-act=cancel]').onclick=cancel;actions.querySelector('[data-act=reset]').onclick=reset;actions.querySelector('[data-act=confirm]').onclick=confirm;
document.addEventListener('pointerdown',e=>{if(drag||busy||e.button!==0||!data||e.target.closest('.capture-controls,.selection-actions'))return;const old=rect?{...rect}:null,inside=e.target.closest('#selection.editable');drag={pointerId:e.pointerId,kind:inside?(e.target.dataset.edge?'resize':'move'):'draw',edge:e.target.dataset.edge,x:e.clientX,y:e.clientY,old};gestureTiming=PaperBridgeInteractionTiming('capture-'+drag.kind);if(drag.kind==='draw'){rect={x:e.clientX,y:e.clientY,width:0,height:0};actions.hidden=true;selection.classList.remove('editable');}e.preventDefault();paint();selection.setPointerCapture(e.pointerId);ensureFrame();});
document.addEventListener('pointermove',e=>{if(!drag||busy||e.pointerId!==drag.pointerId)return;gestureTiming?.point(e);pendingPoint={x:e.clientX,y:e.clientY};schedulePaint();});
document.addEventListener('pointerup',e=>{if(!drag||busy||e.button!==0||e.pointerId!==drag.pointerId)return;const previous=drag.old;updatePoint(e.clientX,e.clientY);releaseDrag();if(rect.width<8||rect.height<8||rect.width*rect.height<180){if(previous){rect=previous;actions.hidden=false;selection.classList.add('editable');paint()}else reset();return;}if(data.confirmation==='adjust'){selection.classList.add('editable');actions.hidden=false;message.textContent='拖动选区或边框调整 · Enter 或 ✓ 确认 · Esc 取消';paint();}else confirm();});
function abortDrag(e){if(!drag||e?.pointerId!==undefined&&e.pointerId!==drag.pointerId)return;const previous=releaseDrag().old;if(previous){rect=previous;actions.hidden=data.confirmation!=='adjust';selection.classList.add('editable');paint()}else reset();}
document.addEventListener('pointercancel',abortDrag);selection.addEventListener('lostpointercapture',abortDrag);window.addEventListener('blur',()=>abortDrag());
window.addEventListener('resize',()=>{abortDrag();viewportWidth=innerWidth;viewportHeight=innerHeight;if(rect){rect.width=Math.min(rect.width,viewportWidth);rect.height=Math.min(rect.height,viewportHeight);rect.x=Math.max(0,Math.min(rect.x,viewportWidth-rect.width));rect.y=Math.max(0,Math.min(rect.y,viewportHeight-rect.height));schedulePaint()}});
document.addEventListener('keydown',e=>{if(e.key==='Escape'){e.preventDefault();cancel();return}if(busy||!rect||drag||e.target.closest('button,select,.language-picker'))return;if(e.key==='Enter'){e.preventDefault();confirm()}else if(data.confirmation==='adjust'&&['ArrowLeft','ArrowRight','ArrowUp','ArrowDown'].includes(e.key)){e.preventDefault();const step=e.shiftKey?10:1;rect.x=Math.max(0,Math.min(innerWidth-rect.width,rect.x+(e.key==='ArrowRight'?step:e.key==='ArrowLeft'?-step:0)));rect.y=Math.max(0,Math.min(innerHeight-rect.height,rect.y+(e.key==='ArrowDown'?step:e.key==='ArrowUp'?-step:0)));paint();}});
document.addEventListener('contextmenu',e=>{e.preventDefault();cancel()});
(async()=>{try{data=await invoke('get_capture');window.PaperBridgeBorder.attachEdges(selection,data);if(data.image)$('screen').src=data.image;document.documentElement.style.setProperty('--capture-dim',data.dim?Math.min(80,data.dim_strength)/100:.02);source.value=data.source;target.value=data.target;languagePicker(source);languagePicker(target);document.title=(data.mode==='copy'||data.mode==='ocr_only')?'研译 · 截图识字':'研译 · 截图翻译';message.textContent=data.confirmation==='adjust'?'拖动选择区域，松开后可调整 · Enter 确认 · Esc 取消':'拖动选择文字区域，松开识别 · 右键或 Esc 取消';if((data.mode==='copy'||data.mode==='ocr_only')){$('arrow').hidden=true;target.closest('.language-picker').hidden=true}}catch(e){message.textContent=String(e)}})();
function pairChanged(){if(source.value===target.value)target.value=source.value==='en'?'zh':'en';if(!data)return;const values=(data.mode==='copy'||data.mode==='ocr_only')?{}:data.mode==='dynamic'?{dynamic_source_language:source.value,dynamic_target_language:target.value}:{ocr_translate_source_language:source.value,ocr_translate_target_language:target.value};if(Object.keys(values).length)invoke('save_settings',{values}).catch(e=>message.textContent=String(e));}
source.addEventListener('change',pairChanged);target.addEventListener('change',pairChanged);$('arrow').onclick=()=>{const previous=source.value;source.value=target.value;target.value=previous;source.dispatchEvent(new Event('change'));target.dispatchEvent(new Event('change'))};

window.__TAURI__.event?.listen('capture-style-changed',e=>window.PaperBridgeBorder.attachEdges(selection,e.payload));
