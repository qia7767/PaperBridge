// Shared model/device/thread editor and settings integration for local engines.
(()=>{
 const invoke=window.__TAURI__.core.invoke,instances=new Set(),pending=new Set(),renderers=new Map();let stateRead=null,latestStates={};
 function fields(host,label,alias){
  host.classList.add('hymt-options');
  host.innerHTML='<label><span data-local-model-label data-hymt="model-label"></span><select data-local-model="model" data-hymt="model"></select></label><label><span>运行设备</span><select data-local-model="device" data-hymt="device" aria-label="运行设备"></select></label><label class="hymt-threads"><span>CPU 线程</span><input data-local-model="threads" data-hymt="threads" type="number" min="0" max="256" title="0 表示自动；CPU 线程也用于 GPU 推理时的辅助计算" aria-label="CPU 线程数"></label><button type="button" class="plain-action" data-hymt="gpu-install" hidden>安装 GPU 引擎</button><span class="hymt-active-summary" role="status"></span><span class="hymt-option-message" role="status"></span>';
  host.querySelector('[data-local-model-label]').textContent=label;
  const model=host.querySelector('[data-local-model=model]'),device=host.querySelector('[data-local-model=device]'),threads=host.querySelector('[data-local-model=threads]');
  model.setAttribute('aria-label',label);for(const [name,field]of Object.entries({model,device,threads}))if(alias)field.setAttribute('data-'+alias,name);
  return{model,device,threads,message:host.querySelector('.hymt-option-message'),summary:host.querySelector('.hymt-active-summary'),gpuInstall:host.querySelector('[data-hymt=gpu-install]')};
 }
 function deviceLabel(device){const name=String(device.name||device.id).replace(/^GPU\s*·\s*/,'').replace(/^NVIDIA GPU\s*·\s*/,'NVIDIA · ');return device.id==='cpu'?'CPU':'GPU · '+name;}
 function deviceOptions(select,values,current){
  select.replaceChildren(...values.map(d=>new Option(deviceLabel(d),d.id)));
  if(current&&![...select.options].some(o=>o.value===current)){const option=new Option(current,current);option.disabled=true;select.append(option);}select.value=current||'cpu';select.title=select.selectedOptions[0]?.textContent||'';
 }
 function modelOptions(select,models,current,caption=m=>m.name){
  select.replaceChildren(...models.map(m=>{const option=new Option(caption(m),m.id);option.title=m.name;option.disabled=!m.installed||m.available===false;option.dataset.installed=String(Boolean(m.installed));return option;}));
  select.value=models.some(m=>m.id===current&&m.installed&&m.available!==false)?current:'';
  select.dataset.installed=select.selectedOptions[0]?.dataset.installed||'false';select.title=select.selectedOptions[0]?.title||'';
 }
 function track(task){pending.add(task);task.finally(()=>pending.delete(task));return task;}
 function refreshStates(){if(!stateRead){stateRead=invoke('model_states').then(states=>{latestStates=states||{};for(const form of instances)form.state(latestStates);}).catch(()=>{}).finally(()=>{stateRead=null;});}return stateRead;}
 function mount(host,info,spec){
  if(host._localModelOptions){if(info)host._localModelOptions.update(info);return host._localModelOptions;}
  const {model,device,threads,message,summary}=fields(host,spec.label,spec.alias);
  let data=null,busy=false,request=0,needsRefresh=false;
  const lock=value=>{for(const field of [model,device,threads])field.disabled=value;model.disabled=value||![...model.options].some(o=>!o.disabled);};
  function devices(current){const list=spec.devices?spec.devices(model.value||data.selected_model,current,data):{values:data.devices||[{id:'cpu',name:'CPU'}],selected:current};
   deviceOptions(device,list.values,list.selected);}
  function state(states=latestStates){const key=states[spec.stateKey]||(data?.active?'loaded':'unloaded');const text={unloaded:'未加载',loading:'正在加载',loaded:'已加载',running:spec.runningLabel||'识别中'}[key]||'未加载';summary.textContent=window.PaperBridgeI18n?.t(text)||text;summary.dataset.state=key;summary.hidden=Boolean(host.closest('#settings-providers,#model-manager'));}
  function update(value){if(!value?.models)return;data=value;
   modelOptions(model,value.models,value.selected_model,spec.caption);devices(value.selected_device);threads.value=value.cpu_threads??0;
   model.title=model.selectedOptions[0]?.title||'';device.title=device.selectedOptions[0]?.textContent||'';lock(busy);state();}
  async function refresh(){if(busy){needsRefresh=true;return;}const token=++request;try{const value=await spec.read();if(token===request)update(value);}catch(error){if(token===request)message.textContent=String(error);}}
  async function save(event){if(!data||busy)return;busy=true;message.textContent='';if(event.target===model)devices(device.value);lock(true);const token=++request;
   try{await invoke('save_settings',{values:{...(model.value?{[spec.fields.model]:model.value}:{}),[spec.fields.device]:device.value,[spec.fields.threads]:Number(threads.value)}});const value=await spec.read();if(token===request){update(value);spec.saved?.(value);}window.notifyUser?.('待用配置已保存',{level:'info',key:spec.stateKey+'-selection'});}
   catch(error){if(token===request)message.textContent=String(error);}
   finally{busy=false;lock(!data);if(needsRefresh){needsRefresh=false;refresh();}}}
  for(const field of [model,device,threads])field.addEventListener('change',event=>track(save(event)));
  const instance={update,refresh,state,fields:Object.values(spec.fields),visible:()=>host.isConnected&&host.getClientRects().length>0};host._localModelOptions=instance;instances.add(instance);lock(true);state();if(info?.models)update(info);else refresh();refreshStates();return instance;
 }
 function syncSettings(){window.PaperBridgeHymtOptions?.syncSettings();
  for(const [kind,selectId,anchorId]of [['translation','provider-select','model-release-settings'],['ocr','ocr-engine','ocr-model-release-settings']]){
   const select=document.getElementById(selectId),anchor=document.getElementById(anchorId);if(!select||!anchor)continue;
   let host=document.getElementById(kind+'-local-model-options');if(!host){host=document.createElement('div');host.id=kind+'-local-model-options';anchor.before(host);}
   const definition=window.PaperBridgeEngines?.local(select.value),renderer=renderers.get(definition?.options);host.hidden=!renderer;
   if(kind==='translation')for(const id of ['hymt-preload','hymt3-preload']){const checkbox=document.getElementById(id);if(checkbox)checkbox.closest('label').hidden=definition?.preloadControl!==id;}
   if(renderer){if(host.dataset.renderer!==definition.options||host.dataset.localEngine!==select.value){host.replaceChildren();if(host._localModelOptions)instances.delete(host._localModelOptions);delete host._localModelOptions;host.dataset.renderer=definition.options;host.dataset.localEngine=select.value;}renderer.mount(host,definition);}
  }
 }

 function refreshProfiles(keys){if(!keys||keys.some(k=>/^hymt/.test(k)))window.PaperBridgeHymtOptions?.refresh();for(const form of instances)if(!keys||form.fields.some(k=>keys.includes(k)))form.refresh();}
 function refreshVisible(){window.PaperBridgeHymtOptions?.refreshVisible();for(const form of instances)if(form.visible())form.refresh();}
 window.addEventListener('paperbridge-settings-opened',refreshVisible);window.addEventListener('focus',refreshVisible);document.getElementById('tab-providers')?.addEventListener('click',refreshVisible);
 window.PaperBridgeLocalModelOptions={fields,deviceLabel,deviceOptions,modelOptions,mount,registerSettingsRenderer:(id,renderer)=>renderers.set(id,renderer),syncSettings,refreshProfiles,settled:()=>Promise.all([...pending])};
 window.__TAURI__.event?.listen('model-state-changed',refreshStates);
 window.addEventListener('model-states-updated',event=>{latestStates=event.detail||{};for(const form of instances)form.state(latestStates);});
 window.addEventListener('paperbridge-language-changed',refreshStates);
})();
