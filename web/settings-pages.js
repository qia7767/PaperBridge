(()=>{
 const invoke=window.__TAURI__.core.invoke,maps=window.PAPERBRIDGE_SETTINGS_PAGE_FIELDS,page=document.body.dataset.settingsPage;
 const baselines={};
 const tr=s=>window.PaperBridgeI18n?.t(s)||s;
 const external='<svg class="new-window-icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M14 3h7v7m0-7-9 9M10 5H4v15h15v-6"/></svg>';
 function values(which){if(which==='windows')return window.PaperBridgeToolbarSettings.values();if(which==='dynamic')return window.PaperBridgeDynamic.values();const out={};for(const [key,id]of Object.entries(maps[which])){if(!id)continue;const e=document.getElementById(id);out[key]=key==='ocr_model_release_policy'?(e.dataset.residentPolicy||e.value):e.type==='checkbox'?e.checked:e.type==='number'?Number(e.value):e.value}return out}
 function scope(which,input){return Object.fromEntries(Object.entries(input).filter(([k])=>which==='windows'?['result_toolbar','result_toolbar_preview_widths','result_styles'].includes(k):Object.hasOwn(maps[which]||{},k)))}
 function applyRaw(which,v,baseline=null){
  if(which==='windows'){const now=values(which),merged=structuredClone(now);for(const key of ['result_toolbar','result_toolbar_preview_widths','result_styles'])for(const kind of ['translation','ocr_only','dynamic'])if(v[key]?.[kind]!==undefined&&(!baseline||JSON.stringify(now[key]?.[kind])===JSON.stringify(baseline[key]?.[kind])))merged[key][kind]=structuredClone(v[key][kind]);window.PaperBridgeToolbarSettings.read(merged);return;}
  if(which==='dynamic'){const now=values(which),merged={...now};for(const [key,value]of Object.entries(v))if(!baseline||JSON.stringify(now[key])===JSON.stringify(baseline[key]))merged[key]=value;window.PaperBridgeDynamic.read(merged);return;}
  const now=values(which);let changedFields=false;for(const [key,id]of Object.entries(maps[which])){if(!id||!Object.hasOwn(v,key))continue;const e=document.getElementById(id),old=baseline?.[key]??(e.type==='checkbox'?false:undefined);if(baseline&&now[key]!==old)continue;if(JSON.stringify(now[key])===JSON.stringify(v[key]))continue;changedFields=true;if(e.type==='checkbox')e.checked=v[key]===true;else{if(key==='ocr_model_release_policy')delete e.dataset.residentPolicy;e.value=v[key];}e.dispatchEvent(new Event('change'))}if(which==='providers'){if(changedFields){providerForm();syncModelReleasePolicy();}const changed=Object.entries(maps.providers).filter(([key,id])=>!id&&Object.hasOwn(v,key)&&JSON.stringify(currentSettings?.[key])!==JSON.stringify(v[key])).map(([key])=>key);if(changed.length)window.PaperBridgeLocalModelOptions?.refreshProfiles(changed);}if(typeof syncWindowReuse==='function')syncWindowReuse();if(typeof previewCaptureBorder==='function')previewCaptureBorder();
 }
 function apply(...args){const h=window.PaperBridgeSettingsHistory;return h?h.silently(()=>applyRaw(...args)):applyRaw(...args)}
 function view(which){return{values:values(which),scrollTop:document.querySelector('.settings-body').scrollTop,...(which==='windows'?window.PaperBridgeToolbarSettings.view():{})}}
 window.PaperBridgeSettingsPages={markBaseline(){for(const p of ['windows','tools','shortcuts','dynamic','providers'])baselines[p]=structuredClone(values(p))},saveValues:input=>page?scope(page,input):input,values,apply};
 if(!page){
  for(const which of ['windows','tools','shortcuts','dynamic','providers']){const root=document.getElementById('settings-'+which),button=document.createElement('button');button.type='button';button.className='plain-action settings-page-detach';button.innerHTML='<span>在新窗口打开</span>'+external;button.title='在新窗口中编辑当前设置页面';button.onclick=async()=>{if(button.disabled)return;button.disabled=true;button.setAttribute('aria-busy','true');try{if(which==='providers')await Promise.all([window.PaperBridgeHymtOptions?.settled(),window.PaperBridgeLocalModelOptions?.settled()]);await invoke('open_settings_window',{page:which,view:view(which)})}catch(e){window.notifyUser?.('无法打开设置窗口',{level:'error',detail:String(e)})}finally{button.disabled=false;button.removeAttribute('aria-busy')}};if(which==='windows')root.querySelector('.toolbar-kind-heading').append(button);else{const h=root.querySelector('h3'),heading=document.createElement('div');heading.className='settings-section-heading';h.before(heading);heading.append(h,button)}}
 }else{
  const root=document.getElementById('settings-'+page),controls=document.createElement('div');controls.className='manager-window-controls';controls.innerHTML='<button data-window="minimize" title="最小化" aria-label="最小化">'+PaperBridgeIcons.minus+'</button><button data-window="maximize" title="最大化／还原" aria-label="最大化／还原"><svg viewBox="0 0 24 24"><rect x="5" y="5" width="14" height="14" rx="1"/></svg></button><button data-window="close" title="关闭" aria-label="关闭">'+PaperBridgeIcons.close+'</button>';controls.onclick=e=>{const b=e.target.closest('[data-window]');if(b)invoke('settings_window_action',{action:b.dataset.window})};
  const heading=page==='windows'?root.querySelector('.toolbar-kind-heading'):(()=>{const title=root.querySelector('h3'),row=document.createElement('div');root.prepend(row);row.append(title);return row;})();heading.classList.add('settings-page-heading');settings.append(controls);
  function dragSurface(e){
   if(e.target.closest('button,input,select,textarea,a,label,.language-picker,.language-options,.toolbar-preview-window,[role=button],[role=combobox],[role=slider],[contenteditable=true]'))return false;
   const body=settings.querySelector('.settings-body'),r=body.getBoundingClientRect();
   if(body.contains(e.target)&&((body.offsetWidth>body.clientWidth&&e.clientX>=r.right-(body.offsetWidth-body.clientWidth))||(body.offsetHeight>body.clientHeight&&e.clientY>=r.bottom-(body.offsetHeight-body.clientHeight))))return false;
   const top=settings.getBoundingClientRect().top;
   return (e.clientY>=top&&e.clientY<top+48)||Boolean(e.target.closest('.settings-page-heading,.toolbar-preview'));
  }
  let pendingDrag=null;
  settings.addEventListener('pointerdown',e=>{pendingDrag=e.button===0&&dragSurface(e)?{id:e.pointerId,x:e.clientX,y:e.clientY}:null;});
  settings.addEventListener('pointermove',e=>{
   if(!pendingDrag||pendingDrag.id!==e.pointerId)return;
   if(!(e.buttons&1)){pendingDrag=null;return;}
   if(Math.hypot(e.clientX-pendingDrag.x,e.clientY-pendingDrag.y)<3)return;
   pendingDrag=null;e.preventDefault();invoke('settings_window_action',{action:'drag'}).catch(()=>{});
  });
  for(const event of ['pointerup','pointercancel'])settings.addEventListener(event,()=>pendingDrag=null);
  window.addEventListener('blur',()=>pendingDrag=null);
  settings.addEventListener('dblclick',e=>{if(e.button===0&&dragSurface(e)){pendingDrag=null;e.preventDefault();invoke('settings_window_action',{action:'maximize'}).catch(()=>{});}});
  let revision=0;async function show(v){const n=++revision;settingsView.tab=page;await openSettings();if(n!==revision)return;selectSettingsTab(page);apply(page,v?.values||{});if(page==='windows')window.PaperBridgeSettingsHistory?.silently(()=>window.PaperBridgeToolbarSettings.setView(v||{}));window.PaperBridgeSettingsHistory?.begin();requestAnimationFrame(()=>{document.querySelector('.settings-body').scrollTop=Number(v?.scrollTop)||0})}
  let received=false;window.__TAURI__.event.listen('settings-window-view',e=>{received=true;show(e.payload)}).then(()=>invoke('settings_window_view')).then(v=>{if(!received)show(v)}).catch(e=>{window.notifyUser?.('无法打开设置窗口',{level:'error',detail:String(e)})});settings.addEventListener('close',()=>invoke('settings_window_action',{action:'close'}));
 }
 window.__TAURI__.event.listen('settings-page-saved',e=>{const p=e.payload;if(!['windows','tools','shortcuts','dynamic','providers'].includes(p.page)||!p.values)return;apply(p.page,p.values,baselines[p.page]||(typeof currentSettings==='object'?currentSettings:null));baselines[p.page]={...(baselines[p.page]||{}),...structuredClone(p.values)};if(typeof currentSettings==='object'&&currentSettings)Object.assign(currentSettings,p.values)});
})();
