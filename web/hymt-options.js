// Settings and Model Management share the editor, but keep each engine's profile separate.
(function(){
 const invoke=window.__TAURI__.core.invoke,instances=new Set(),pending=new Set();let revision=0,modelStates=null,stateRequest=0;
 const localEngine=value=>value==='hymt3'?'hymt3':'hymt';
 function track(task){pending.add(task);task.finally(()=>pending.delete(task));return task;}
 function refreshAll(){revision++;for(const instance of instances)instance.refresh();}
 function setModelStates(value){stateRequest++;modelStates=value||{};for(const instance of instances)instance.state();}
 async function refreshState(){if(typeof window.refreshModelControls==='function')return window.refreshModelControls();const token=++stateRequest;try{const value=await invoke('model_states');if(token===stateRequest)setModelStates(value);}catch{}}
 function mount(host,data,engine){
  if(host._hymtOptions){host._hymtOptions.select(engine||data?.engine||host.dataset.hymtEngine,data);return host._hymtOptions;}
  host.classList.add('hymt-options');
  host.innerHTML='<label><span data-hymt="model-label"></span><select data-hymt="model"></select></label><label><span>运行设备</span><select data-hymt="device" aria-label="运行设备"></select></label><label class="hymt-threads"><span>CPU 线程</span><input data-hymt="threads" type="number" min="0" max="256" title="0 表示自动；CPU 线程也用于 GPU 推理时的辅助计算" aria-label="CPU 线程数"></label><button type="button" class="plain-action" data-hymt="gpu-install" hidden>安装 GPU 引擎</button><div class="hymt-active-summary" role="status"><span class="hymt-state-label"></span><span class="hymt-active-detail"></span><span class="hymt-state-note"></span></div><span class="hymt-option-message" role="status"></span>';
  const model=host.querySelector('[data-hymt=model]'),device=host.querySelector('[data-hymt=device]'),threads=host.querySelector('[data-hymt=threads]'),message=host.querySelector('.hymt-option-message'),summary=host.querySelector('.hymt-active-summary'),gpuInstall=host.querySelector('[data-hymt=gpu-install]');let family=localEngine(engine||data?.engine),ready=false,busy=false,active=null,request=0,options=null;
  function renderState(){
   if(!ready)return;
   const state=modelStates?.[family]||(options?.active?'loaded':'unloaded');active=state==='unloaded'?null:(modelStates?modelStates[family+'_active']:options?.active);
   const selected={hymt_model_id:model.value,hymt_device:device.value,hymt_cpu_threads:Number(threads.value)},actual=active||selected;
   const name=options.models.find(m=>m.id===actual.hymt_model_id)?.name||actual.hymt_model_id;
   const gpu=(options.devices||[]).find(d=>d.id===actual.hymt_device)?.name?.replace(/\s*\([^)]*MiB[^)]*\)\s*$/,'')||actual.hymt_device;
   const deviceName=actual.hymt_device==='cpu'?'CPU':'GPU · '+gpu;
   const different=active&&Object.keys(selected).some(key=>selected[key]!==active[key]);
   const note=state==='unloaded'?'首次翻译时按所选模型和设备运行，也可手动加载':different?(state==='running'?'本次仍使用上面的配置；下次按需运行使用所选配置':'待用配置与当前模型不同；释放后再加载才能切换'):state==='running'?'本次按需运行，完成后自动释放':'';
   const translate=value=>window.PaperBridgeI18n?.t(value)||value;
   const texts=[{unloaded:'未加载',loading:'正在加载',loaded:'已常驻',running:'按需运行中'}[state]||'未加载',(active?'实际使用：{0} · {1}':'待用配置：{0} · {1}'),note];
   texts[1]=translate(texts[1]).replace('{0}',()=>name||'').replace('{1}',()=>deviceName||'');
   for(const [index,selector]of ['.hymt-state-label','.hymt-active-detail','.hymt-state-note'].entries()){const element=summary.querySelector(selector),text=index===1?texts[index]:translate(texts[index]);if(element.textContent!==text)element.textContent=text;}
   if(summary.hidden)summary.hidden=false;if(summary.dataset.state!==state)summary.dataset.state=state;summary.classList.toggle('selection-differs',Boolean(different));
  }
  function lock(value){for(const element of [model,device,threads])element.disabled=value;}
  function update(value){if(!value?.models||(value.engine&&value.engine!==family))return;options=value;ready=true;gpuInstall.hidden=value.gpu_installed!==false;
   model.replaceChildren(...value.models.map(m=>{const o=new Option(m.name,m.id);o.disabled=!m.installed||m.available===false;o.dataset.installed=String(Boolean(m.installed));return o}));model.value=value.selected_model;model.dataset.installed=model.selectedOptions[0]?.dataset.installed||'false';
   device.replaceChildren(...(value.devices||[{id:'cpu',name:'CPU'}]).map(d=>new Option(d.id==='cpu'?'CPU':'GPU · '+d.name,d.id)));
   if(![...device.options].some(o=>o.value===value.selected_device)){const o=new Option(value.selected_device,value.selected_device);o.disabled=true;device.append(o);}device.value=value.selected_device;
   model.title=model.selectedOptions[0]?.textContent||'';device.title=device.selectedOptions[0]?.textContent||'';threads.value=value.cpu_threads??0;lock(busy);renderState();
  }
  async function refresh(){const token=++request,version=revision,selectedFamily=family;try{const value=await invoke('hymt_options',{engine:selectedFamily});if(token===request&&version===revision&&selectedFamily===family)update(value);}catch(error){if(token===request&&selectedFamily===family)message.textContent=String(error);}}
  function select(next,value){const changed=family!==localEngine(next);family=localEngine(next);host.dataset.hymtEngine=family;const label=family==='hymt3'?'HY-MT3 模型':'HY-MT1.5 模型';host.querySelector('[data-hymt=model-label]').textContent=label;model.setAttribute('aria-label',label);if(changed){request++;ready=false;message.textContent='';summary.hidden=true;lock(true);}if(value)update(value);else if(changed||!ready)refresh();}
  async function save(){if(!ready||busy)return;busy=true;message.textContent='';lock(true);const selectedFamily=family,wasActive=Boolean(active)&&summary.dataset.state!=='running',values={[family+'_model_id']:model.value,[family+'_device']:device.value,[family+'_cpu_threads']:Number(threads.value)};try{
   await invoke('save_settings',{values});refreshAll();window.dispatchEvent(new Event('hymt-selection-changed'));window.notifyUser?.('待用配置已保存',{level:'info',key:'hymt-selection-'+selectedFamily,detail:wasActive?'当前模型保持不变；释放后再手动加载所选模型':'未自动加载；首次翻译时会按需运行，也可手动加载'});window.refreshModelControls?.();
  }catch(error){if(selectedFamily===family)message.textContent=String(error);}finally{busy=false;refresh();}}
  for(const element of [model,device,threads]){element.disabled=true;element.addEventListener('change',()=>track(save()));}
  gpuInstall.onclick=()=>track((async()=>{if(gpuInstall.disabled)return;const selectedFamily=family;gpuInstall.disabled=true;gpuInstall.setAttribute('aria-busy','true');try{await invoke('model_tool',{action:selectedFamily+'_gpu_install'});refreshAll();window.notifyUser?.('GPU 引擎已安装，尚未加载模型',{level:'success'});}catch(error){window.notifyUser?.('GPU 引擎安装失败',{level:'error',detail:String(error)});}finally{gpuInstall.disabled=false;gpuInstall.removeAttribute('aria-busy');}})());
  const instance={update,refresh,select,state:renderState};host._hymtOptions=instance;instances.add(instance);select(family,data);refreshState();return instance;
 }
 let settingsHost;
 function syncSettings(){const provider=document.getElementById('provider-select'),local=document.getElementById('hymt-settings');if(!provider||!local)return;if(!settingsHost){settingsHost=document.createElement('div');local.after(settingsHost);}settingsHost.hidden=!['hymt','hymt3'].includes(provider.value);document.getElementById('hymt-preload').closest('label').hidden=provider.value==='hymt3';document.getElementById('hymt3-preload').closest('label').hidden=provider.value!=='hymt3';if(!settingsHost.hidden)mount(settingsHost,null,provider.value);}
 window.PaperBridgeHymtOptions={mount,syncSettings,setModelStates,settled:()=>Promise.all([...pending])};
 window.addEventListener('hymt-model-state-changed',refreshAll);
 window.addEventListener('paperbridge-language-changed',()=>{for(const instance of instances)instance.state();});
 window.__TAURI__.event?.listen('model-state-changed',refreshState);
 window.addEventListener('focus',()=>{if(instances.size)refreshState();});
 for(const id of ['hymt-preload','hymt3-preload']){const checkbox=document.getElementById(id);if(checkbox)checkbox.closest('label').title='仅控制程序启动时是否提前加载；未加载时，首次翻译仍会按所选配置运行';}
 document.getElementById('provider-select')?.addEventListener('change',syncSettings);document.getElementById('tab-providers')?.addEventListener('click',syncSettings);
})();
