const invoke=window.__TAURI__.core.invoke,$=id=>document.getElementById(id);
const source=$('source-language'),target=$('target-language'),input=$('source-text'),output=$('translated-text'),engine=$('engine'),button=$('retranslate'),message=$('result-message');
const languageNames=Object.fromEntries(window.PAPERBRIDGE_LANGUAGES.map(l=>[l.code,l.name]));
const forceButton=$('force-retranslate'),ocrEngine=$('result-ocr-engine');
languagePicker(source);languagePicker(target);
const translateIcon=button.innerHTML;
let optionsReady=false;let rejectedInput=false;let jobInputRevision=0,ocrWaiting=false,jobRevision=0,earlyJobUpdates=new Map(),earlyReplacement=null;let payload=null,revision=0,busy=false,queued=false,queuedForce=false,editedResult=false,collapsed=false,scale=1,pinned=true,closed=false,directionLocked=false,lockedSource=null,lockedTarget=null;
window.addEventListener('pagehide',()=>{closed=true;revision++});
let noticeLifecycle;function status(value,error=false){noticeLifecycle?.cancel();message.classList.remove('fade-out');message.replaceChildren();message.style.color=error?'var(--pb-danger,#b91c1c)':'var(--pb-text-secondary,#475569)';const show=!!value&&(error||/已复制|已自动复制|内容已更改|已加入翻译记忆|译文已修改/.test(value));message.hidden=!show;if(!show)return;const label=document.createElement('span');label.textContent=value;const close=document.createElement('button');close.type='button';close.className='toast-close';close.setAttribute('aria-label','关闭提示');close.innerHTML=PaperBridgeIcons.close;message.append(label,close);message.setAttribute('role',error?'alert':'status');noticeLifecycle=PaperBridgeNoticeTimer(message,error?8000:5000,()=>{message.hidden=true});close.onclick=noticeLifecycle.dismiss;}
let progressPhase='';
function syncPlaceholders(){const recognizing=ocrWaiting||progressPhase==='ocr',translating=busy||progressPhase==='translation';input.placeholder=recognizing?'正在识别文字…':payload?.mode==='ocr_only'?'识别出的文字将显示在这里':'输入需要翻译的文字';output.placeholder=recognizing?'正在识别文字…':translating?'正在翻译…':'译文将显示在这里';input.setAttribute('aria-busy',String(recognizing));output.setAttribute('aria-busy',String(recognizing||translating));}
function setProgressPhase(phase=''){progressPhase=phase;syncPlaceholders();}
// Pending jobs keep the last readable result. Only an explicit completed empty
// result or the clear button removes text; unchanged values also preserve selection.
function syncResultText(value){if(value.error)return;const waiting=value.pending===true||value.ocr_pending===true;if(typeof value.source==='string'&&(!value.ocr_pending||value.source)&&input.value!==value.source)input.value=value.source;if(typeof value.translated==='string'&&(!waiting||value.translated)&&output.value!==value.translated)output.value=value.translated;}
function syncPin(){$('pin').setAttribute('aria-pressed',String(pinned));$('pin').title=pinned?'取消置顶':'置顶';$('pin').setAttribute('aria-label',$('pin').title)}
function fitInitial(){const editors=collapsed?[output]:[input,output];let height=340;for(const editor of editors){const measure=document.createElement('div'),css=getComputedStyle(editor);Object.assign(measure.style,{position:'fixed',visibility:'hidden',pointerEvents:'none',width:editor.clientWidth+'px',font:css.font,lineHeight:css.lineHeight,whiteSpace:'pre-wrap',overflowWrap:'anywhere'});measure.textContent=editor.value||' ';document.body.append(measure);height=Math.max(height,Math.ceil(measure.getBoundingClientRect().height+window.innerHeight-editor.clientHeight+2));measure.remove()}return invoke('result_fit',{height}).catch(()=>{})}
function fill(select,value,automatic=false){if(automatic){const opt=document.createElement('option');opt.value='auto';opt.textContent='自动检测';select.append(opt)}for(const l of window.PAPERBRIDGE_LANGUAGES){const o=document.createElement('option');o.value=l.code;o.textContent=l.name;select.append(o)}select.value=value;if(!select.value)select.value='en'}
window.PaperBridgeResultOptions={patch:options=>{if(payload&&optionsReady)invoke('result_save_options',{options}).catch(()=>{})}};
function directionOptions(locked=directionLocked){return{direction_locked:locked,...(locked?{direction_source:directionLocked&&lockedSource?lockedSource:source.value,direction_target:directionLocked&&lockedTarget?lockedTarget:target.value}:{})};}
function normalizeDirection(value){if(!directionLocked||!lockedSource||!lockedTarget||value.mode==='ocr_only'||(value.source_code===lockedSource&&value.target_code===lockedTarget))return value;const corrected={...value,source_code:lockedSource,target_code:lockedTarget};if(value.translated){corrected.translated='';corrected.pending=!value.ocr_pending&&!!value.source?.trim()&&value.mode!=='dynamic';}return corrected;}
function syncDirection(){const active=directionLocked&&payload?.mode!=='ocr_only';if(active){source.value=lockedSource;target.value=lockedTarget;}for(const select of [source,target]){select.disabled=false;const trigger=select.closest('.language-picker')?.querySelector('.language-trigger');if(trigger)trigger.disabled=false;}const toggle=$('direction-lock');toggle.innerHTML=active?window.PaperBridgeIcons.lock:window.PaperBridgeIcons.unlock;toggle.setAttribute('aria-pressed',String(active));toggle.setAttribute('aria-label',active?'解锁翻译方向':'锁定翻译方向');toggle.title=active?'翻译方向已锁定；新的截图、划词和剪贴板内容沿用此方向。点击解锁。':'锁定当前翻译方向，避免复用小窗时被任务默认语言覆盖';$('swap-result').disabled=active;refreshAuto();}
$('direction-lock').onclick=async()=>{const locked=!directionLocked;if(locked&&(source.value==='auto'||source.value===target.value)){status('请先选择明确且不同的原文和译文语言，再锁定方向',true);return;}const toggle=$('direction-lock'),options=directionOptions(locked);toggle.disabled=true;try{if(locked&&payload?.mode==='dynamic')await invoke('dynamic_control',{action:'languages',value:{source:options.direction_source,target:options.direction_target}});await invoke('result_save_options',{options});directionLocked=locked;lockedSource=options.direction_source||null;lockedTarget=options.direction_target||null;syncDirection();}catch(e){status(String(e),true)}finally{toggle.disabled=false;}};
function store(){window.PaperBridgeResultOptions.patch({collapsed,scale,pinned,...directionOptions()});}
function setCollapsed(value){collapsed=value;document.querySelector('.result-editors').classList.toggle('collapsed',value);const toggle=$('toggle-source');toggle.innerHTML=value?window.PaperBridgeIcons.showSource:window.PaperBridgeIcons.hideSource;toggle.title=value?'显示原文':'隐藏原文';toggle.setAttribute('aria-label',toggle.title);toggle.setAttribute('aria-expanded',String(!value));toggle.dataset.collapsed=String(value);store()}
function setScale(value){const next=Math.max(.1,Math.min(2,Math.round(value*10)/10));if(next===scale)return;scale=next;document.documentElement.style.setProperty('--result-text-scale',scale);$('font-scale').textContent=Math.round(scale*100)+'%';store()}
let wheelZoomTimer,lastWheelZoom=-Infinity;
document.addEventListener('wheel',event=>{
 if(!document.hasFocus()||!event.ctrlKey||event.altKey||event.metaKey||!Number.isFinite(event.deltaY)||event.deltaY===0)return;
 event.preventDefault();clearTimeout(wheelZoomTimer);const step=event.deltaY<0?.1:-.1,wait=Math.max(0,70-(performance.now()-lastWheelZoom));
 const zoom=()=>{if(!document.hasFocus())return;lastWheelZoom=performance.now();setScale(scale+step)};if(wait)wheelZoomTimer=setTimeout(zoom,wait);else zoom();
},{passive:false});
for(const name of ['pagehide','blur'])window.addEventListener(name,()=>clearTimeout(wheelZoomTimer));
function fitEngine(){engine.title=payload?.mode==='ocr_only'?'切换 OCR 引擎，重新识别当前截图；仅用于此小窗':engine.selectedOptions[0]?.textContent||'翻译引擎';}
window.addEventListener('engine-presets-updated',fitEngine);
function refreshAuto(){source.querySelector('[value="auto"]').disabled=directionLocked||!(engine.value.startsWith('preset:')||['google','lingva','libretranslate','openai','openai-compatible','gemini','anthropic','deepl'].includes(engine.value));if(source.selectedOptions[0]?.disabled)source.value='en'}
function changed(auto=false){revision++;if(auto)translate();else status('内容已修改，点击翻译更新结果')}
async function translate(force=false){if(["dynamic","ocr_only"].includes(payload?.mode))return;if(ocrWaiting)return;if(busy){queued=true;queuedForce=queuedForce||force;return}const text=input.value;if(!text.trim()){status('请输入需要翻译的文字',true);return}if(source.value===target.value){status('原文与译文语言不能相同',true);return}const version=revision;busy=true;syncPlaceholders();button.disabled=true;forceButton.disabled=true;forceButton.setAttribute('aria-busy',String(force));button.innerHTML='<svg class="spinner" viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="8"/></svg>';button.setAttribute('aria-label','正在翻译');status('正在翻译…');try{const result=await invoke('translate',{text,source:source.value,target:target.value,engine:engine.value,autoCopy:false,library:window.PaperBridgeLibrary?.value(),force});if(closed)return;if(revision!==version){status('内容已更改，请重新翻译');return}output.value=result;editedResult=false;status('翻译完成');if(payload.auto_copy){await invoke('copy_text',{text:result});if(!closed&&version===revision)status('译文已自动复制')}}catch(e){if(!closed&&revision===version)status(String(e),true)}finally{busy=false;setProgressPhase();if(!closed){button.disabled=ocrWaiting;forceButton.disabled=ocrWaiting;forceButton.removeAttribute('aria-busy');if(ocrWaiting)setOCRWaiting(true);else{button.innerHTML=translateIcon;button.setAttribute('aria-label','翻译');}if(queued){queued=false;const again=queuedForce;queuedForce=false;translate(again)}}}}
input.addEventListener('input',()=>{editedResult=false;changed()});output.addEventListener('input',()=>{editedResult=true;revision++;status('译文已修改，可记住这次修订')});engine.addEventListener('change',()=>{fitEngine();if(window.PaperBridgeResultModes?.engine())return;refreshAuto();store();changed(true)});for(const select of [source,target])select.addEventListener('change',async()=>{
 if(source.value===target.value){status('请选择不同的原文与译文语言',true);revision++;return}
 if(directionLocked&&payload?.mode!=='ocr_only'){
  lockedSource=source.value;lockedTarget=target.value;
  try{await invoke('result_save_options',{options:directionOptions()})}catch(e){status(String(e),true);return}
 }
 if(window.PaperBridgeResultModes?.languages())return;editedResult=false;output.value='';changed(true);
});
$('swap-result').addEventListener('click',()=>{if(directionLocked||source.value==='auto')return;const old=source.value;source.value=target.value;target.value=old;if(payload?.mode==='dynamic'){window.PaperBridgeResultModes.languages();return}const text=input.value;input.value=output.value;output.value=text;editedResult=false;changed(true)});
$('toggle-source').addEventListener('click',()=>setCollapsed(!collapsed));$('font-minus').addEventListener('click',()=>setScale(scale-.1));$('font-plus').addEventListener('click',()=>setScale(scale+.1));$('pin').addEventListener('click',async()=>{try{await invoke('result_pin',{pinned:!pinned});pinned=!pinned;syncPin();store()}catch(e){status(String(e),true)}});
for(const [id,editor,label] of [['copy-source',input,'原文'],['copy-result',output,'译文']])$(id).addEventListener('click',async()=>{if(!editor.value)return;try{await invoke('copy_text',{text:editor.value});status(label+'已复制')}catch(e){status(String(e),true)}});button.addEventListener('click',()=>{if(!window.PaperBridgeResultModes?.manual(false))translate(false)});forceButton.addEventListener('click',()=>{if(!window.PaperBridgeResultModes?.manual(true))translate(true)});document.addEventListener('keydown',e=>{if(window.PaperBridgeResultModes?.shortcut(e))return;if(e.ctrlKey&&!e.altKey&&!e.shiftKey&&!e.metaKey&&e.key==='Enter'&&payload?.mode!=='dynamic'){e.preventDefault();if(!busy)translate(false)}if(e.key==='Escape'&&!activeLanguagePopup){invoke('result_close').catch(e=>status(String(e),true))}});
function setOCRWaiting(value){ocrWaiting=value;button.disabled=value;forceButton.disabled=value;syncPlaceholders();if(value){button.innerHTML='<svg class="spinner" viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="8"/></svg>';button.setAttribute('aria-label','正在识别文字')}else{button.innerHTML=translateIcon;button.setAttribute('aria-label','翻译')}window.PaperBridgeResultModes?.button();}
function applyJobUpdate(value){if(closed||!value?.id)return;if(!payload){const previous=earlyJobUpdates.get(value.id);if(!previous||value.job_revision>previous.job_revision)earlyJobUpdates.set(value.id,value);return}if(value.id!==payload.id)return;value=window.PaperBridgeLibrary?.normalize(normalizeDirection(value))||normalizeDirection(value);if(window.PaperBridgeResultModes?.accept(value))return;if(rejectedInput)return;if(closed||value.job_revision<=jobRevision)return;jobRevision=value.job_revision;setOCRWaiting(false);if(revision!==jobInputRevision){status('内容已更改，已保留当前输入');return}payload={...payload,...value};if(value.error){status(value.error,true);return}syncResultText(value);if(value.pending)translate();else if(value.translated&&payload.auto_copy)invoke('copy_text',{text:value.translated}).catch(e=>status(String(e),true));document.fonts.ready.then(()=>requestAnimationFrame(fitInitial));}
let presentationTask=null,presentationSequence=0;
const presentationFrame=()=>new Promise(resolve=>{let timer=setTimeout(resolve,100);requestAnimationFrame(()=>requestAnimationFrame(()=>{clearTimeout(timer);resolve()}))});
async function preparePresentation(){
 const config=await window.PaperBridgeSettings.read();
 await window.PaperBridgeEngines?.ready;
 window.PaperBridgeAppearance?.apply(config);
 await window.PaperBridgeResultSkin?.configure(config);
 window.PaperBridgeToolbarRender?.configure(config);
 await Promise.all([window.PaperBridgeLibrary?.ready,window.PaperBridgeResultModes?.ready]);
 document.querySelector('.result-main').getBoundingClientRect();await document.fonts.ready;
 await window.PaperBridgeToolbarRender?.updateConstraints(true);await presentationFrame();
 await fitInitial();await presentationFrame();
 window.PaperBridgeToolbar?.reflow(document.querySelector('.result-toolbar'));await window.PaperBridgeToolbarRender?.updateConstraints(true);
 document.documentElement.removeAttribute('data-result-loading');
}
async function notifyPresented(){
 const sequence=++presentationSequence;
 if(!presentationTask)presentationTask=preparePresentation().catch(error=>{status('无法读取翻译结果：'+String(error),true);document.documentElement.removeAttribute('data-result-loading')});
 await presentationTask;if(closed||sequence!==presentationSequence)return;
 const presentedRevision=payload?.job_revision||0;
 try{if(await invoke('result_ready',{revision:presentedRevision})===false)return;await presentationFrame();if(!closed&&sequence===presentationSequence)await invoke('result_presented',{revision:presentedRevision});}catch(error){status(String(error),true)}
}
const jobListenerReady=window.__TAURI__.event?.listen('result-update',e=>applyJobUpdate(e.payload));
(async()=>{try{if(document.readyState!=='complete')await new Promise(resolve=>document.addEventListener('DOMContentLoaded',resolve,{once:true}));await jobListenerReady;payload=await invoke('get_result');document.title=payload.mode==='ocr'?'研译 · 截图翻译':payload.mode==='text'?'研译 · 文本翻译':'研译 · 划词翻译';fill(source,payload.source_code||'en',true);fill(target,payload.target_code||'zh');input.value=payload.source||'';output.value=payload.translated||'';engine.value=payload.engine;if(!engine.value){const option=document.createElement('option');option.value=payload.engine;option.textContent=payload.engine;engine.append(option);engine.value=payload.engine}const saved=payload.window_options||{};directionLocked=saved.direction_locked===true;lockedSource=source.value;lockedTarget=target.value;pinned=saved.pinned!==false;syncPin();refreshAuto();fitEngine();languagePicker(source);languagePicker(target);syncDirection();setCollapsed(saved.collapsed===true);setScale(typeof saved.scale==='number'?saved.scale:1);if(saved.pinned===false){await invoke('result_pin',{pinned:false});pinned=false;$('pin').setAttribute('aria-pressed','false')}jobRevision=payload.job_revision||0;setOCRWaiting(payload.ocr_pending===true);window.PaperBridgeResultModes?.init(payload);optionsReady=true;store();window.dispatchEvent(new CustomEvent('result-options-ready',{detail:saved}));if(payload.error)status(payload.error,true);else status(payload.auto_copy&&!payload.pending?'译文已自动复制':'结果可复制');if(earlyReplacement){const latest=earlyReplacement;earlyReplacement=null;replaceResult(latest)}else if(payload.pending)translate();const earlyJobUpdate=earlyJobUpdates.get(payload.id);earlyJobUpdates.clear();if(earlyJobUpdate)applyJobUpdate(earlyJobUpdate);notifyPresented();Promise.resolve(window.PaperBridgeEngines?.ready).then(()=>{if(!closed){refreshAuto();fitEngine();}});}catch(e){status('无法读取翻译结果：'+String(e),true);button.disabled=true;document.documentElement.removeAttribute('data-result-loading');invoke('result_ready',{revision:null}).catch(()=>{})}})();

async function windowAction(action){try{const maximized=await invoke('result_window_action',{action});if(action==='maximize'){document.body.dataset.windowMaximized=String(maximized===true);$('window-maximize').title=maximized?'还原':'最大化';$('window-maximize').setAttribute('aria-label',$('window-maximize').title)}}catch(e){status(String(e),true)}}
$('window-minimize').addEventListener('click',()=>windowAction('minimize'));$('window-maximize').addEventListener('click',()=>windowAction('maximize'));$('window-close').addEventListener('click',()=>invoke('result_close').catch(e=>status(String(e),true)));
window.PaperBridgeDrag($('window-drag-handle'),()=> 'move');window.PaperBridgeDrag(document.body,e=>e.altKey?'move':null);
const titlebar=document.querySelector('.result-toolbar');window.PaperBridgeDrag(titlebar,e=>e.target.closest('button,select,input,label,.language-picker,.interval-control')?null:'move');titlebar.addEventListener('dblclick',e=>{if(!e.target.closest('button,select,input,label,.language-picker,.interval-control'))windowAction('maximize')});
// Invisible, paint-free edges replace Tauri's WebView-clipping resize overlay.
for(const edge of ['n','s','w','e','nw','ne','sw','se']){const handle=document.createElement('div');handle.className='popup-resize-edge';handle.dataset.edge=edge;handle.setAttribute('aria-hidden','true');handle.onpointerdown=e=>{if(e.button!==0)return;e.preventDefault();e.stopPropagation();windowAction('resize:'+edge)};document.querySelector('.result-main').append(handle)}

$('clear-source').onclick=()=>{revision++;jobRevision++;queued=false;queuedForce=false;editedResult=false;setOCRWaiting(false);input.value='';output.value='';if(payload){payload.pending=false}status('');input.focus()};
function replaceResult(value){
 if(!payload){earlyReplacement=value;return;}if(value.id!==payload.id||closed||window.PaperBridgeResultModes?.rejectReplacement(value))return;value=window.PaperBridgeLibrary?.normalize(normalizeDirection(value))||normalizeDirection(value);
 if(value.client_revision!=null&&value.client_revision!==revision){rejectedInput=true;return;}rejectedInput=false;
 revision++;jobInputRevision=revision;jobRevision=value.job_revision||0;payload=value;editedResult=false;queued=false;queuedForce=false;setOCRWaiting(value.ocr_pending===true);
 syncResultText(value);source.value=value.source_code||'en';target.value=value.target_code||'zh';engine.value=value.engine;refreshAuto();fitEngine();window.PaperBridgeResultModes?.init(value);syncDirection();
 if(value.error)status(value.error,true);else if(value.pending)translate();notifyPresented();
}
window.__TAURI__.event.listen('result-replace',e=>replaceResult(e.payload));

window.addEventListener('terms-notice',e=>status(e.detail.text,e.detail.error));

let ocrChoiceExplicit=false;
Promise.resolve(window.PaperBridgeEngines?.ready).then(c=>{if(!ocrChoiceExplicit&&c?.ocr_engine)ocrEngine.value=c.ocr_engine});
ocrEngine.onchange=async()=>{ocrChoiceExplicit=true;try{
 await invoke('result_set_ocr_engine',{engine:ocrEngine.value});
 if(payload?.mode==='ocr_only'){engine.value=ocrEngine.value;engine.dispatchEvent(new Event('change'))}
}catch(e){status(String(e),true)}};
