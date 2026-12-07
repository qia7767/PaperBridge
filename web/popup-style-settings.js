(()=>{const S=PaperBridgePopupStyle;let styles=S.defaults(),mode='translation',root,canvas;
 const tr=s=>window.PaperBridgeI18n?.t(s)||s;
 let library={revision:-1,presets:{}},loaded=false,loading=null,working=false,fonts=[],fontLoading=null;
 function fontOptions(select){const value=select.value;select.replaceChildren(new Option(tr('跟随系统字体'),''));for(const name of [...new Set([...(value?[value]:[]),...fonts])])select.append(new Option(name,name));select.value=value}
 function loadFonts(){if(fontLoading)return;fontLoading=invoke('fonts').then(result=>{fonts=(result.families||[]).filter(name=>typeof name==='string'&&name);for(const select of root?.querySelectorAll('select[data-font-family]')||[])fontOptions(select)}).catch(e=>window.notifyUser?.('无法读取字体列表',{level:'error',detail:String(e)}));}
 const selected={translation:'',ocr_only:'',dynamic:''},known={translation:false,ocr_only:false,dynamic:false};
 const invoke=(action,kind=mode,value=null)=>window.__TAURI__.core.invoke('popup_style_action',{action,kind,value});
 const rows=kind=>library.presets?.[kind]||[];
 const defaultId='paperbridge-default',presetFor=(kind,id)=>id===defaultId?S.defaultPreset(kind):rows(kind).find(p=>p.id===id);
 function snapshot(kind=mode){const values=PaperBridgeToolbarSettings.values();return{style:S.clean(styles)[kind],controls:values.result_toolbar[kind].map(({id,background,opacity,border,border_opacity})=>({id,background,opacity,border,border_opacity}))}}
 function signature(v){return JSON.stringify({style:S.clean({translation:v.style}).translation,controls:[...(v.controls||[])].map(({id,background,opacity,border,border_opacity})=>({id,background:background??null,opacity:opacity??100,border:border??null,border_opacity:border_opacity??100})).sort((a,b)=>a.id.localeCompare(b.id))})}
 function accept(value){if(value?.presets&&(value.revision??0)>=(library.revision??-1))library=value;loaded=true;renderPresets()}
 async function load(force=false){if(loaded&&!force)return; if(loading)return loading;loading=invoke('list').then(accept).catch(e=>window.notifyUser?.('无法读取样式预设',{level:'error',detail:String(e)})).finally(()=>loading=null);return loading}
 async function beforeSave(values){
  if(!values?.result_styles)return{apply:true};
  if(working)throw new Error(tr('样式预设操作正在进行，请稍后保存设置'));
  const stylesToSave=S.clean(values.result_styles),defaults=PaperBridgeToolbar.defaults(),pending=[];
  for(const kind of Object.keys(selected)){
   const id=selected[kind],preset=presetFor(kind,id),value={style:stylesToSave[kind],controls:values.result_toolbar?.[kind]||defaults[kind]};
   if(preset&&id!==defaultId&&signature(preset)!==signature(value))pending.push({kind,id,name:preset.name,value});
  }
  if(!pending.length)return{apply:true};
  working=true;renderPresets();
  try{
   const labels={translation:'翻译小窗',ocr_only:'截图识字小窗',dynamic:'实时翻译小窗'};
   const action=await PaperBridgeConfirm.actions('当前命名预设有尚未更新的样式修改，请选择保存方式。',{
    title:'保存样式修改',preview:pending.map(p=>tr(labels[p.kind])+' · '+p.name).join('\n'),
    actions:[
     {value:'update',label:'仅更新预设',description:'只更新所列命名预设，不保存其他设置，也不应用到当前小窗。'},
     {value:'update_apply',label:'更新预设并应用',description:'更新所列命名预设，同时保存设置并应用到对应类型的小窗。',primary:true},
     {value:'custom',label:'仅应用当前样式',description:'将当前样式保存并应用至“当前自定义预设”，命名预设保持不变。'}
    ]
   });
   if(!action)return{apply:false};
   if(action==='custom')return{apply:true,detach:pending};
   let count=0;
   try{for(const p of pending){const result=await invoke('update',p.kind,{id:p.id,...p.value});count++;selected[p.kind]=p.id;known[p.kind]=true;accept(result)}}
   catch(error){if(count)throw new Error(tr('部分预设已更新，尚未保存设置：{0}').replace('{0}',()=>String(error)));throw error;}
   if(action==='update')window.notifyUser?.('预设已更新，尚未应用到小窗',{level:'success'});
   return{apply:action==='update_apply',updated:true};
  }finally{working=false;renderPresets()}
 }
 function saved(plan){if(!plan?.detach)return;for(const p of plan.detach)if(selected[p.kind]===p.id){selected[p.kind]='';known[p.kind]=true}renderPresets();}
 function read(c){
  const next=S.fromSettings(c),defaults=PaperBridgeToolbar.defaults();
  for(const kind of Object.keys(known)){
   // A save echo must keep the named preset selected, so Update remains available.
   const same=known[kind]&&signature(snapshot(kind))===signature({style:next[kind],controls:c?.result_toolbar?.[kind]||defaults[kind]});
   if(!same){known[kind]=false;selected[kind]=''}
  }
  styles=next;
 }
 function hint(){const label=document.getElementById('popup-preset-hint');if(!label)return;const preset=presetFor(mode,selected[mode]);if(selected[mode]===defaultId&&signature(preset)!==signature(snapshot())){selected[mode]='';renderPresets();return}const text=preset&&signature(preset)!==signature(snapshot())?'当前样式已修改，点击“更新预设”保存修改':'';label.hidden=!text||document.getElementById('settings-windows').hidden;if(label.textContent!==tr(text))label.textContent=tr(text)}
 function renderPresets(){const host=root?.querySelector('.popup-style-presets');if(!host)return;if(!document.getElementById('popup-preset-hint')){const notice=document.createElement('p');notice.id='popup-preset-hint';notice.className='settings-note';notice.hidden=true;document.getElementById('settings-message').before(notice)}
  if(!known[mode]&&loaded){selected[mode]=[S.defaultPreset(mode),...rows(mode)].find(x=>signature(x)===signature(snapshot()))?.id||'';known[mode]=true}
  if(selected[mode]!==defaultId&&!rows(mode).some(x=>x.id===selected[mode]))selected[mode]='';
  host.innerHTML='<div class="popup-preset-row"><label>样式预设<select id="popup-preset-select" aria-label="样式预设" data-i18n-ignore></select></label><div class="popup-preset-actions"><button type="button" class="plain-action" id="popup-preset-new">新建预设</button><button type="button" class="plain-action" id="popup-preset-copy">复制样式</button><button type="button" class="plain-action" id="popup-preset-update">更新预设</button><button type="button" class="plain-action" id="popup-preset-rename">重命名</button><button class="plain-action" id="popup-style-import" type="button" title="导入一个样式文件到当前编辑区；点击“新建预设”可保存到列表">导入预设</button><button class="plain-action" id="popup-style-export" type="button" title="导出当前编辑的单个样式，包含未保存的修改；不导出整个预设库">导出预设</button><button type="button" class="plain-action danger-text" id="popup-preset-delete">删除预设</button></div></div>';
  const select=host.querySelector('select');select.append(new Option(tr('默认样式'),defaultId),new Option(tr('当前自定义预设'),''));for(const item of rows(mode))select.append(new Option(item.name,item.id));select.value=selected[mode];select.disabled=working||!loaded;select.setAttribute('aria-label',tr('样式预设'));languagePicker(select,{flags:false});select.closest('.language-picker').setAttribute('data-i18n-ignore','');
  select.onchange=()=>{const kind=mode,preset=presetFor(kind,select.value);selected[kind]=select.value;known[kind]=true;if(preset){styles[kind]=S.clean({[kind]:preset.style})[kind];PaperBridgeToolbarSettings.importColors(preset.controls,kind)}else hint()};
  for(const action of ['new','copy','update','rename','delete']){const b=host.querySelector('#popup-preset-'+action);b.disabled=working||!loaded||(!['new','copy'].includes(action)&&(!selected[mode]||selected[mode]===defaultId));b.onclick=()=>manage(action,b)}for(const action of ['import','export']){const b=host.querySelector('#popup-style-'+action);b.disabled=working;b.onclick=()=>transfer(action)}hint();
 }
 async function manage(action,button){if(working)return;const kind=mode,id=selected[kind],preset=presetFor(kind,id),data=snapshot(kind);working=true;button.disabled=true;button.setAttribute('aria-busy','true');
  try{let value={id,...data},operation=action;
   if(action==='new'){const name=await PaperBridgeConfirm.prompt('新建样式预设','',{inputLabel:'预设名称'});if(!name)return;value={...data,name};operation='create'}
   if(action==='copy'){const base=preset?.name||tr('当前自定义预设'),suggested=[...tr(base)].slice(0,55).join('')+'_copy';const name=await PaperBridgeConfirm.prompt('复制样式',suggested,{inputLabel:'预设名称'});if(!name)return;value={...data,name};operation='create'}
   if(action==='rename'){const name=await PaperBridgeConfirm.prompt('重命名样式预设',preset.name,{inputLabel:'预设名称'});if(!name||name===preset.name)return;value={id,name}}
   if(action==='delete'){if(!await PaperBridgeConfirm.ask('删除这个样式预设？当前小窗样式和其他预设不会改变。',{title:'删除样式预设',confirmLabel:'删除预设',preview:preset.name}))return;value={id}}
   const result=await invoke(operation,kind,value);selected[kind]=result.selected_id||'';known[kind]=true;accept(result);window.notifyUser?.(action==='delete'?'样式预设已删除':action==='rename'?'样式预设已重命名':'样式预设已保存',{level:'success'});
  }catch(e){window.notifyUser?.('无法处理样式预设',{level:'error',detail:String(e)})}finally{working=false;button.disabled=false;button.removeAttribute('aria-busy');renderPresets()}
 }
 window.__TAURI__.event?.listen('popup-style-presets-changed',e=>{if((e.payload?.revision??0)>(library.revision??-1)){loaded=false;if(root?.getClientRects().length)load(true)}});

 async function transfer(action){if(working)return;const requestedMode=mode,data=snapshot(requestedMode);working=true;renderPresets();const b=root.querySelector('#popup-style-'+action);b?.setAttribute('aria-busy','true');
  try{const v=await invoke(action,requestedMode,data);if(action==='import'){selected[requestedMode]='';known[requestedMode]=true;styles[requestedMode]=S.clean({[requestedMode]:v.style})[requestedMode];PaperBridgeToolbarSettings.importColors(v.controls,requestedMode)}window.notifyUser?.(action==='import'?'样式预设已导入，可新建预设保存到列表':'样式预设已导出',{level:'success'})}catch(err){if(String(err)!=='已取消')window.notifyUser?.('无法处理样式预设',{level:'error',detail:String(err)})}finally{working=false;renderPresets()}
 }
 function draw(){if(!root){root=document.createElement('section');root.className='toolbar-style-editor';document.querySelector('.toolbar-preview').after(root)}const s=styles[mode];root.innerHTML='<div class="toolbar-style-title"><h3>小窗样式</h3></div><div class="popup-style-presets"></div><div class="toolbar-style-preferences"><label class="check-row" title="勾选后，此类小窗使用预设颜色与透明度，不受深色模式影响；未勾选时，深色模式优先使用系统深色配色，切回浅色后恢复预设。三类小窗分别保存。"><input type="checkbox" id="popup-style-priority"><span>预设颜色优先</span></label><label class="check-row" title="使用默认设置打开小窗时生效；若选择延续上次关闭时的选项，则以上次沉浸状态为准。"><input type="checkbox" id="popup-style-immersive"><span>默认开启沉浸模式</span></label><label class="check-row" title="同时控制普通模式与沉浸模式。关闭后仍可使用滚轮、触控板或键盘滚动。三类小窗分别保存。"><input type="checkbox" id="popup-style-scrollbars"><span>开启滚动条</span></label><label class="check-row" title="控制窗口外侧的阴影，关闭后边框与背景保持不变。三类小窗分别保存。"><input type="checkbox" id="popup-style-shadow"><span>显示窗口阴影</span></label></div><div class="popup-style-highlight"><label class="check-row"><input type="checkbox" id="popup-style-sentence-highlight" data-style-field="sentence_highlight_enabled"><span>句子对照高亮</span></label><label class="highlight-color-field">高亮颜色<input type="color" id="popup-style-sentence-color" data-style-field="sentence_highlight_color" title="选择对照高亮颜色"></label></div><div class="popup-style-fields" id="popup-style-background"></div>';
 const field=(container,label,key,type,value,update)=>{const l=document.createElement('label');l.append(document.createTextNode(label));const input=document.createElement(type==='font'?'select':'input');if(type!=='font')input.type=type;input.dataset.styleField=key;input.setAttribute('aria-label',tr(label));
 if(type==='font'){input.dataset.fontFamily='';input.id='popup-style-'+key.replace('.','-');if(value)input.append(new Option(value,value));input.value=value;fontOptions(input);input.onchange=()=>{update(input.value);preview()}}else{input.value=value;if(type==='number'){input.min=key.endsWith('size')?'10':'0';input.max=key.endsWith('size')?'200':key==='scrollbar_width'?'20':key==='scrollbar_radius'?'10':'100';if(key==='scrollbar_width')input.min='4'}input.oninput=()=>{update(type==='number'?Number(input.value):input.value);preview()}}
 l.append(input);container.append(l);if(type==='number')PaperBridgeNumberControl.attach(input);if(type==='font'){fontPicker(input);input.closest('.language-picker').setAttribute('data-i18n-ignore','')}};
 const background=root.querySelector('#popup-style-background');field(background,'背景颜色','background','color',s.background,v=>s.background=v);field(background,'背景不透明度（%）','background_opacity','number',s.background_opacity,v=>s.background_opacity=v);field(background,'边框颜色','border','color',s.border,v=>s.border=v);field(background,'边框不透明度（%）','border_opacity','number',s.border_opacity,v=>s.border_opacity=v);
 const scrollbarSection=document.createElement('section');scrollbarSection.className='popup-style-side';scrollbarSection.hidden=!s.immersive_scrollbars;scrollbarSection.innerHTML='<h4>滚动条样式</h4><div class="popup-style-fields"></div>';root.append(scrollbarSection);
 for(const [key,label,type]of [['scrollbar_color','滑块颜色','color'],['scrollbar_opacity','滑块不透明度（%）','number'],['scrollbar_track','轨道颜色','color'],['scrollbar_track_opacity','轨道不透明度（%）','number'],['scrollbar_width','滚动条宽度（像素）','number'],['scrollbar_radius','滚动条圆角（像素）','number']])field(scrollbarSection.querySelector('.popup-style-fields'),label,key,type,s[key],v=>s[key]=v);
 for(const side of ['source','target']){const section=document.createElement('section');section.className='popup-style-side';const h=document.createElement('h4');h.textContent=side==='source'?'原文样式':'译文样式';section.append(h);const fields=document.createElement('div');fields.className='popup-style-fields';section.append(fields);root.append(section);for(const [key,label,type]of [['color','字体颜色','color'],['opacity','文字不透明度（%）','number'],['font','字体','font'],['size','字号','number'],['background','背景颜色','color'],['background_opacity','背景不透明度（%）','number'],['border','边框颜色','color'],['border_opacity','边框不透明度（%）','number']])field(fields,label,side+'.'+key,type,s[side][key],v=>s[side][key]=v)}
 const priority=root.querySelector('#popup-style-priority');priority.checked=s.preset_priority;priority.onchange=()=>{s.preset_priority=priority.checked;preview()};const immersive=root.querySelector('#popup-style-immersive');immersive.checked=s.immersive_default;immersive.onchange=()=>{s.immersive_default=immersive.checked;preview()};

 const scrollbars=root.querySelector('#popup-style-scrollbars');scrollbars.checked=s.immersive_scrollbars;scrollbars.onchange=()=>{s.immersive_scrollbars=scrollbars.checked;scrollbarSection.hidden=!scrollbars.checked;preview()};
 const highlight=root.querySelector('#popup-style-sentence-highlight'),highlightColor=root.querySelector('#popup-style-sentence-color');highlight.checked=s.sentence_highlight_enabled;highlightColor.value=s.sentence_highlight_color;highlightColor.disabled=!highlight.checked;highlight.onchange=()=>{s.sentence_highlight_enabled=highlight.checked;highlightColor.disabled=!highlight.checked;preview()};highlightColor.oninput=()=>{s.sentence_highlight_color=highlightColor.value;preview()};
 const shadow=root.querySelector('#popup-style-shadow');shadow.checked=s.window_shadow;shadow.onchange=()=>{s.window_shadow=shadow.checked;preview()};renderPresets();load();loadFonts();
 }
 function preview(){if(canvas){canvas.dataset.immersive=String(styles[mode].immersive_default);canvas.dataset.previewMode=mode;S.apply(canvas,S.clean(styles)[mode]);window.PaperBridgeToolbarSettings?.refreshPreviewSize();hint();window.PaperBridgeSettingsHistory?.capture('windows')}}
 window.PaperBridgePopupStyleSettings={read,beforeSave,saved,values:()=>structuredClone(S.clean(styles)),setMode:(next,el)=>{mode=next;canvas=el;draw();preview()},resetCurrent:c=>{styles[mode]=S.fromSettings(c)[mode];selected[mode]='';known[mode]=true},updatePresetHint:hint,applyPreview:preview};new MutationObserver(preview).observe(document.documentElement,{attributes:true,attributeFilter:['data-theme']});new MutationObserver(hint).observe(document.getElementById('settings-windows'),{attributes:true,attributeFilter:['hidden']});
})();
