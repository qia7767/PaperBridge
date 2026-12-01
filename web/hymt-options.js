// The same local-model selection is used by Settings and Model Management.
(function(){
 const invoke=window.__TAURI__.core.invoke,instances=new Set();let revision=0,pending=Promise.resolve();
 function mount(host,data){
  if(host._hymtOptions){if(data)host._hymtOptions.update(data);return host._hymtOptions;}
  host.classList.add('hymt-options');
  host.innerHTML='<label><span>HY-MT 模型</span><select data-hymt="model" aria-label="HY-MT 模型"></select></label><label><span>运行设备</span><select data-hymt="device" aria-label="HY-MT 运行设备" title="CPU 使用系统调度；GPU 只列出已安装引擎检测到的设备。切换只保存待用配置，不加载或释放模型。"></select></label><label class="hymt-threads"><span>CPU 线程</span><input data-hymt="threads" type="number" min="0" max="256" title="0 表示自动；CPU 线程也用于 GPU 推理时的辅助计算" aria-label="HY-MT CPU 线程数"></label><button type="button" class="plain-action" data-hymt="gpu-install" hidden>安装 GPU 引擎</button><span class="hymt-active-summary" hidden></span><span class="hymt-option-message" role="status"></span>';
  const model=host.querySelector('[data-hymt=model]'),device=host.querySelector('[data-hymt=device]'),threads=host.querySelector('[data-hymt=threads]'),message=host.querySelector('.hymt-option-message'),summary=host.querySelector('.hymt-active-summary'),gpuInstall=host.querySelector('[data-hymt=gpu-install]');let ready=false,busy=false,active=null;
  function update(value){if(!value?.models)return;ready=true;gpuInstall.hidden=value.gpu_installed!==false;active=value.active;summary.hidden=!active;if(active){const name=value.models.find(m=>m.id===active.hymt_model_id)?.name||active.hymt_model_id;summary.textContent='当前已加载：'+name+' · '+(active.hymt_device==='cpu'?'CPU':active.hymt_device);}
   model.replaceChildren(...value.models.map(m=>{const o=new Option(m.name,m.id);o.disabled=!m.installed;o.dataset.installed=String(Boolean(m.installed));return o}));model.value=value.selected_model;model.dataset.installed=model.selectedOptions[0]?.dataset.installed||'false';
   device.replaceChildren(...(value.devices||[{id:'cpu',name:'CPU'}]).map(d=>new Option(d.id==='cpu'?'CPU':'GPU · '+d.name,d.id)));
   if(![...device.options].some(o=>o.value===value.selected_device)){const o=new Option(value.selected_device,value.selected_device);o.disabled=true;device.append(o);}device.value=value.selected_device;
   threads.value=value.cpu_threads??0;for(const e of [model,device,threads])e.disabled=busy;
  }
  async function refresh(){const token=revision;try{const data=await invoke('hymt_options');if(token===revision)update(data);}catch(e){message.textContent=String(e);}}
  async function save(){if(!ready||busy)return;busy=true;message.textContent='';for(const e of [model,device,threads])e.disabled=true;try{
   await invoke('save_settings',{values:{hymt_model_id:model.value,hymt_device:device.value,hymt_cpu_threads:Number(threads.value)}});
   revision++;for(const other of instances)other.refresh();window.dispatchEvent(new Event('hymt-selection-changed'));window.notifyUser?.('待用配置已保存',{level:'info',key:'hymt-selection',detail:active?'当前模型保持不变；释放后再手动加载所选模型':'未自动加载；点击加载模型后才会载入'});window.refreshModelControls?.();
  }catch(e){message.textContent=String(e);refresh();}finally{busy=false;for(const e of [model,device,threads])e.disabled=false;}}
  for(const e of [model,device,threads]){e.disabled=true;e.addEventListener('change',()=>{pending=save();});}
  gpuInstall.onclick=async()=>{if(gpuInstall.disabled)return;gpuInstall.disabled=true;gpuInstall.setAttribute('aria-busy','true');try{await invoke('model_tool',{action:'hymt_gpu_install'});revision++;for(const other of instances)other.refresh();window.notifyUser?.('GPU 引擎已安装，尚未加载模型',{level:'success'});}catch(e){window.notifyUser?.('GPU 引擎安装失败',{level:'error',detail:String(e)});}finally{gpuInstall.disabled=false;gpuInstall.removeAttribute('aria-busy');}};
  const instance={update,refresh};host._hymtOptions=instance;instances.add(instance);if(data)update(data);else refresh();return instance;
 }
 window.PaperBridgeHymtOptions={mount,settled:()=>pending};
 window.addEventListener('hymt-model-state-changed',()=>{revision++;for(const other of instances)other.refresh();});
 const local=document.getElementById('hymt-settings');if(local){const host=document.createElement('div');local.after(host);const sync=()=>{host.hidden=!['hymt'].includes(document.getElementById('provider-select').value);if(!host.hidden)mount(host);};document.getElementById('provider-select').addEventListener('change',sync);document.getElementById('tab-providers').addEventListener('click',sync);}
})();
