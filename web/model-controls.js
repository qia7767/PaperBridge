let liveModelStates={},modelPollTimer,modelStateRequest=0;const pendingModelLoads=new Map(),modelButtonVersions=new Map();
function localTranslationKey(){const definition=window.PaperBridgeEngines?.local($('provider-select').value,currentSettings);return definition?.category==='translation'?definition.runtimeKey:null}
function localOcrKey(){const definition=window.PaperBridgeEngines?.local($('ocr-engine').value,currentSettings);return definition?.category==='ocr'?definition.runtimeKey:null}
function renderModelControls(){
 for(const [id,key]of [['translation-model-control',localTranslationKey()],['ocr-model-control',localOcrKey()]]){
  const b=$(id);if(!b)continue;
  const state=pendingModelLoads.has(key)?'loading':liveModelStates[key]||'unloaded';
  b.dataset.state=state;if(b.dataset.renderedState!==state){b.dataset.renderedState=state;b.replaceChildren();
  if(['loading','running'].includes(state)){const icon=document.createElementNS('http://www.w3.org/2000/svg','svg');icon.setAttribute('viewBox','0 0 24 24');icon.setAttribute('aria-hidden','true');icon.classList.add('model-load-spinner');const circle=document.createElementNS('http://www.w3.org/2000/svg','circle');circle.setAttribute('cx','12');circle.setAttribute('cy','12');circle.setAttribute('r','8');icon.append(circle);b.append(icon);b.setAttribute('aria-busy','true');}else b.removeAttribute('aria-busy');
  const caption=document.createElement('span');caption.textContent={unloaded:'加载模型',loading:'取消加载',loaded:'释放模型',running:'停止本次翻译'}[state];b.append(caption);}
  b.title={unloaded:'将当前模型加载到内存；首次使用时也会按需加载',loading:'取消本次加载并释放已分配的内存',loaded:'释放当前实际加载的模型，保留磁盘文件；随后可加载下拉框所选模型',running:'停止当前按需推理并释放内存，保留磁盘文件'}[state];
 }
 $('ocr-model-controls').hidden=!localOcrKey();
 $('hymt-settings').hidden=!localTranslationKey();
}
function updateModelControls(states){liveModelStates=states||{};window.dispatchEvent(new CustomEvent('model-states-updated',{detail:liveModelStates}));window.PaperBridgeHymtOptions?.setModelStates(liveModelStates);renderModelControls()}
async function refreshModelControls(){clearTimeout(modelPollTimer);const request=++modelStateRequest;try{const states=await invoke('model_states')||{};if(request!==modelStateRequest)return;updateModelControls(states)}catch(e){if(request===modelStateRequest)renderModelControls()}finally{if(request===modelStateRequest&&settings.open&&$('tab-providers').classList.contains('active')&&document.visibilityState!=='hidden')modelPollTimer=setTimeout(refreshModelControls,1500)}}
async function controlModel(kind){
 await Promise.all([window.PaperBridgeHymtOptions?.settled(),window.PaperBridgeLocalModelOptions?.settled()]);const key=kind==='translation'?localTranslationKey():localOcrKey();if(!key)return;
 const id=kind==='translation'?'translation-model-control':'ocr-model-control',b=$(id),state=b.dataset.state;
 const action=['loading','running'].includes(state)?'cancel':state==='loaded'?'unload':'load',version=(modelButtonVersions.get(key)||0)+1;modelButtonVersions.set(key,version);modelStateRequest++;
 if(action==='load'){pendingModelLoads.set(key,version);liveModelStates[key]='loading'}else{pendingModelLoads.delete(key);b.disabled=true}
 renderModelControls();
 const noticeKey='model-loading-'+key;const selected=document.querySelector('#settings-providers [data-hymt=model]'),device=document.querySelector('#settings-providers [data-hymt=device]');const detail=['hymt','hymt3'].includes(key)?[selected?.selectedOptions[0]?.textContent||(key==='hymt3'?'HY-MT3':'HY-MT1.5'),device?.selectedOptions[0]?.textContent||''].filter(Boolean).join(' · '):key==='paddleocr'?'PaddleOCR-VL-1.8':key==='ocr'?'RapidOCR':key==='easyocr'?'EasyOCR':key==='windowsocr'?'Windows OCR':key==='tesseract'?'Tesseract':'Argos';if(action==='load')window.notifyUser?.('正在后台加载模型',{key:noticeKey,detail,loading:true,duration:0});else window.dismissUserNotice?.(noticeKey);
 try{
  const source=kind==='translation'?$('source').value:$('ocr-source').value,target=kind==='translation'?$('target').value:$('ocr-target').value;
  const states=await invoke('model_control',{engine:key,action,source:source==='auto'?'en':source,target});
  if(modelButtonVersions.get(key)!==version)return;
  modelStateRequest++;updateModelControls(states);window.dispatchEvent(new Event('hymt-model-state-changed'));window.dispatchEvent(new Event('hymt-selection-changed'));
  window.notifyUser?.(state==='running'?'已停止本次翻译':{load:'模型已加载',cancel:'已取消加载',unload:'模型已释放'}[action],{key:noticeKey,level:action==='load'?'success':'info',detail:action==='unload'?'已释放内存，模型文件保留':''});
 }catch(e){if(modelButtonVersions.get(key)===version&&!String(e).includes('已取消加载'))window.notifyUser?.('模型操作失败',{key:noticeKey,level:'error',detail:String(e)})}
 finally{if(pendingModelLoads.get(key)===version)pendingModelLoads.delete(key);b.disabled=false;await refreshModelControls()}
}
$('translation-model-control').onclick=()=>controlModel('translation');$('ocr-model-control').onclick=()=>controlModel('ocr');
$('ocr-engine').addEventListener('change',refreshModelControls);$('settings-dialog').addEventListener('close',()=>clearTimeout(modelPollTimer));
$('tab-providers').addEventListener('click',refreshModelControls);
document.addEventListener('visibilitychange',()=>{if(settings.open)refreshModelControls()});
for(const [id,kind]of [['reset-main-geometry','main'],['reset-result-geometry','result'],['reset-window-positions','positions']])$(id).onclick=async()=>{if(!await window.PaperBridgeConfirm.ask(kind==='positions'?'将所有窗口移回屏幕中央？窗口尺寸保持不变。':'重置此类窗口的尺寸与位置？'))return;try{await invoke('reset_window_geometry',{kind});window.notifyUser?.(kind==='positions'?'所有窗口已居中':'窗口尺寸与位置已重置',{level:'success'})}catch(e){window.notifyUser?.('重置失败',{level:'error',detail:String(e)})}};
function setControl(id,value){const el=$(id);if(!el)return;if(el.type==='checkbox'){el.checked=value===true;el.dispatchEvent(new Event('change',{bubbles:true}));}else{if(id==='ocr-model-release-policy')delete el.dataset.residentPolicy;el.value=value??'';el.dispatchEvent(new Event('change',{bubbles:true}))}}
$('settings-reset-page').onclick=async()=>{
 const toolbarPage=document.querySelector('#settings-dialog .settings-tab.active')?.id==='tab-windows';if(!await window.PaperBridgeConfirm.ask(toolbarPage?'恢复当前类型小窗的默认布局和预览宽度？保存设置后生效。':'恢复当前设置页的默认选项？保存设置后生效，不会删除模型或历史记录。'))return;
 try{
  const d=await invoke('default_settings'),tab=document.querySelector('#settings-dialog .settings-tab.active')?.id;
  if(tab==='tab-general')for(const[id,key]of [['interface-language','interface_language'],['ocr-source','ocr_translate_source_language'],['ocr-target','ocr_translate_target_language'],['selection-source','selection_translate_source_language'],['selection-target','selection_translate_target_language'],['dynamic-source','dynamic_source_language'],['dynamic-target','dynamic_target_language'],['result-context-enabled','result_context_enabled'],['auto-copy','copy_translated_text'],['save-history','history'],['save-copy-history','copy_history']])setControl(id,d[key]);
  if(tab==='tab-providers'){setControl('provider-select',d.translator_engine);setControl('ocr-engine',d.ocr_engine);setControl('hymt-preload',d.hymt_preload);setControl('hymt3-preload',d.hymt3_preload);setControl('ocr-preload',d.ocr_preload);setControl('model-release-policy',d.model_release_policy||'window');setControl('model-idle-minutes',d.model_idle_minutes??5);setControl('ocr-model-release-policy',d.ocr_model_release_policy||'window');setControl('ocr-model-idle-minutes',d.ocr_model_idle_minutes??5);providerForm()}
  if(tab==='tab-shortcuts')for(const[key,id]of Object.entries(keyFields))setControl(id,d[key]);
  if(tab==='tab-windows')window.PaperBridgeToolbarSettings?.resetCurrent(d);
  if(tab==='tab-dynamic')window.PaperBridgeDynamic?.read(d);
  if(tab==='tab-tools')for(const[id,key,fallback]of [['capture-line-style','capture_line_style','solid'],['capture-line-width','capture_line_width',2],['hide-on-quick-actions','hide_on_quick_actions',true],['capture-freeze','freeze_screen_on_ocr'],['capture-confirmation','capture_confirmation','instant'],['capture-dim','dim_screen_during_ocr'],['capture-dim-strength','ocr_dim_strength'],['theme','theme'],['font-size','font_size'],['sentence-highlight-enabled','sentence_highlight_enabled',true],['sentence-highlight-color','sentence_highlight_color','#60a5fa'],['download-threads','download_threads',4],['clipboard-interval','clipboard_interval',500],['share-translation-window','share_translation_window',true],['autostart','autostart'],['start-minimized','start_minimized'],['close-behavior','close_behavior','tray'],['result-open-behavior','result_open_behavior','defaults'],['reuse-selection-window','reuse_selection_window',true],['reuse-ocr-window','reuse_ocr_window',true],['reuse-dynamic-window-tools','reuse_dynamic_window',true],['remember-main-geometry','remember_main_geometry'],['remember-geometry','remember_result_geometry'],['outside-close','close_on_outside_click',false]])setControl(id,d[key]??fallback);
  if(tab==='tab-terms'){await window.PaperBridgeTerms?.reset();window.notifyUser?.('词库选项已重置，已保存的内容保留');return}
  if(tab==='tab-models'){window.PaperBridgeModels?.reset();window.notifyUser?.('已重置模型筛选',{detail:'已下载的模型和文件保留'});return}
  previewCaptureBorder();window.PaperBridgeSettingsHistory?.capture();window.notifyUser?.(toolbarPage?'当前类型已恢复默认':'本页已恢复默认',{level:'success',detail:'保存设置后生效'});
 }catch(e){window.notifyUser?.('重置失败',{level:'error',detail:String(e)})}
};
