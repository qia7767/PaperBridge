// Settings edits survive closing a settings webview, but never leave process memory.
(()=>{
 const dialog=document.getElementById('settings-dialog');if(!dialog)return;
 const invoke=window.__TAURI__.core.invoke,tr=s=>window.PaperBridgeI18n?.t(s)||s;
 const scopes=['general','providers','shortcuts','dynamic','windows','tools'],snapshots=new Map(),states=new Map(),restored=new Map();
 const session=Date.now().toString(36)+Math.random().toString(36).slice(2);let gesture=0,ready=false,depth=0,chain=Promise.resolve(),target={},busy=false;
 const dock=document.createElement('span');dock.className='settings-edit-history';
 for(const [action,label,shortcut]of [['undo','撤销','Ctrl+Z'],['redo','重做','Ctrl+Y']]){const b=document.createElement('button');b.id='settings-'+action;b.type='button';b.className='settings-history-button';b.disabled=true;b.innerHTML=PaperBridgeIcons[action];b.title=tr(label+'（'+shortcut+'）');b.setAttribute('aria-label',tr(label));b.onclick=()=>act(action);dock.append(b)}
 document.getElementById('settings-reset-page').after(dock);
 const current=()=>document.body.dataset.settingsPage||document.querySelector('.settings-tab.active')?.id.replace('tab-','')||'general';
 function elements(scope){return [...document.querySelectorAll('#settings-'+scope+' input[id],#settings-'+scope+' select[id]')].filter(e=>!['password','hidden','file'].includes(e.type)&&!e.closest('.manager-api,.terms-manager'))}
 function read(scope){if(scope==='windows')return PaperBridgeToolbarSettings.values();if(scope==='dynamic')return PaperBridgeDynamic.values();return Object.fromEntries(elements(scope).map(e=>[e.id,e.type==='checkbox'?e.checked:e.value]))}
 function rebase(){for(const scope of scopes)snapshots.set(scope,structuredClone(read(scope)))}
 function buttons(){const state=states.get(current())||{};for(const action of ['undo','redo'])document.getElementById('settings-'+action).disabled=busy||!state[action]}
 function queue(fn){chain=chain.then(fn).catch(e=>window.notifyUser?.('无法处理撤销或重做',{level:'error',detail:String(e)}));return chain}
 function refresh(){buttons();const scope=current();if(scopes.includes(scope))queue(async()=>accept(await invoke('settings_history_action',{action:'state',scope})))}
 function diff(a,b,path=[],out=[]){if(JSON.stringify(a)===JSON.stringify(b))return out;const objects=a&&b&&typeof a==='object'&&typeof b==='object',arrays=Array.isArray(a)&&Array.isArray(b);if(objects&&(!Array.isArray(a)&&!Array.isArray(b)||arrays&&a.length===b.length&&a.every((v,i)=>v?.id===b[i]?.id))){for(const key of new Set([...Object.keys(a),...Object.keys(b)]))diff(a[key],b[key],[...path,key],out)}else out.push({path,before:a??null,after:b??null});return out}
 function capture(scope=current()){
  if(!ready||depth||!dialog.open||!scopes.includes(scope))return;const now=structuredClone(read(scope)),before=snapshots.get(scope);snapshots.set(scope,now);if(!before)return;
  const changes=diff(before,now);if(!changes.length)return;rebase();const kind=scope==='windows'?PaperBridgeToolbarSettings.view().kind:'';
  const step={changes,kind,target:scope===current()?structuredClone(target):{},group:session+':'+gesture+':'+scope+':'+JSON.stringify(target)};
  queue(async()=>accept(await invoke('settings_history_action',{action:'record',scope,step})));
 }
 function setPath(root,path,value){let node=root;for(const key of path.slice(0,-1)){if(!node[key]||typeof node[key]!=='object')node[key]={};node=node[key]}node[path.at(-1)]=structuredClone(value)}
 function apply(scope,values,kind){
  if(scope==='windows'){PaperBridgeToolbarSettings.read(values);PaperBridgeToolbarSettings.setView({kind});return}
  if(scope==='dynamic'){PaperBridgeDynamic.read(values);return}
  for(const e of elements(scope)){if(!Object.hasOwn(values,e.id))continue;const value=values[e.id];if(e.type==='checkbox')e.checked=value;else e.value=value;e.dispatchEvent(new Event('change',{bubbles:true}))}
  if(typeof syncWindowReuse==='function')syncWindowReuse();if(typeof previewCaptureBorder==='function')previewCaptureBorder();
 }
 function highlight(scope,where){requestAnimationFrame(()=>{
  const root=document.getElementById('settings-'+scope);if(!root)return;let el;
  if(where?.control)el=root.querySelector('tr[data-control="'+CSS.escape(where.control)+'"]');
  else if(where?.style)el=root.querySelector('[data-style-field="'+CSS.escape(where.style)+'"]')?.closest('label');
  else if(where?.id)el=root.querySelector('#'+CSS.escape(where.id));
  el=el||root.querySelector('h3')||root;el.classList.remove('settings-history-flash');void el.offsetWidth;el.classList.add('settings-history-flash');el.style.scrollMarginTop=(root.querySelector('.toolbar-preview')?.offsetHeight||0)+12+'px';el.scrollIntoView({block:'nearest'});setTimeout(()=>el.classList.remove('settings-history-flash'),1500);
 })}
 function accept(data){if(!data||!scopes.includes(data.scope))return;const old=states.get(data.scope);if(!old||data.revision>=old.revision)states.set(data.scope,data);buttons();
  if(!data.changes||data.revision<=(restored.get(data.scope)||0))return;restored.set(data.scope,data.revision);
  if(!dialog.open)return;depth++;try{const values=read(data.scope);for(const change of data.changes)setPath(values,change.path,change.value);apply(data.scope,values,data.kind);rebase();if(data.scope===current())highlight(data.scope,data.target)}finally{depth--}
 }
 function act(action){const scope=current();if(!scopes.includes(scope)||busy)return;capture(scope);gesture++;busy=true;buttons();queue(async()=>{try{accept(await invoke('settings_history_action',{action,scope}))}finally{busy=false;buttons()}})}
 function locate(e){const el=e.target,row=el.closest?.('tr[data-control]'),field=el.closest?.('[data-style-field]');target={control:row?.dataset.control||'',style:field?.dataset.styleField||'',id:el.id||''}}
 dialog.addEventListener('pointerdown',e=>{if(e.target.closest('.settings-body')||e.target.closest('#settings-reset-page')){gesture++;locate(e)}},true);
 dialog.addEventListener('focusin',e=>{if(e.target.closest('.settings-body')){gesture++;locate(e)}},true);
 for(const event of ['input','change','click','keyup'])dialog.addEventListener(event,e=>{if(!e.target.closest('.settings-body')||depth)return;if(event==='input'||event==='change')locate(e);queueMicrotask(()=>capture())});
 dialog.addEventListener('keydown',e=>{if(!e.ctrlKey&&!e.altKey&&!e.metaKey&&e.target.type==='checkbox'&&[' ','Enter'].includes(e.key)){gesture++;locate(e)}},true);
 document.addEventListener('keydown',e=>{if(!dialog.open||!e.ctrlKey||e.altKey||e.metaKey||e.target.closest('.app-confirm-dialog,.app-color-dialog,textarea,[contenteditable=true],.font-search[data-font-editing=true]')||e.target.id?.startsWith('key-'))return;const key=e.key.toLowerCase();if(key==='z'||key==='y'){e.preventDefault();e.stopImmediatePropagation();act(key==='y'||e.shiftKey?'redo':'undo')}},true);
 document.querySelectorAll('.settings-tab').forEach(b=>b.addEventListener('click',()=>queueMicrotask(refresh)));
 dialog.addEventListener('close',()=>ready=false);
 window.__TAURI__.event?.listen('settings-history-changed',e=>accept(e.payload));
 window.PaperBridgeSettingsHistory={startGesture(input){gesture++;locate({target:input})},transaction(input){gesture++;locate({target:input});const scope=current(),before=structuredClone(read(scope)),where=structuredClone(target),kind=scope==='windows'?PaperBridgeToolbarSettings.view().kind:'',property=input.dataset.field==='border'?'border':'background';depth++;let finished=false;return commit=>{if(finished)return;finished=true;try{if(!commit){const now=read(scope);if(scope==='windows'&&where.control){const previous=before.result_toolbar[kind].find(r=>r.id===where.control),row=now.result_toolbar[kind].find(r=>r.id===where.control);if(previous&&row)row[property]=previous[property]??null}else if(scope==='windows'&&where.style){const path=['result_styles',kind,...where.style.split('.')];let value=before;for(const key of path)value=value[key];setPath(now,path,value)}else if(where.id&&Object.hasOwn(before,where.id))now[where.id]=before[where.id];apply(scope,now,kind)}}finally{depth--}if(commit){snapshots.set(scope,before);capture(scope)}else rebase()}},opening(){ready=false},begin(){rebase();ready=true;gesture++;refresh()},capture,settled:()=>chain,silently(fn){depth++;try{return fn()}finally{depth--;if(ready)rebase()}}};
 if(dialog.open)window.PaperBridgeSettingsHistory.begin();
})();
