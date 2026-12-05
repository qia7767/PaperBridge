// Match the HY model editor's layout and shared dropdown controls.
(()=>{
 const invoke=window.__TAURI__.core.invoke,instances=new Set();
 function mount(host,info){
  if(host._paddleOptions){host._paddleOptions.update(info);return;}
  host.classList.add('hymt-options');
  host.innerHTML='<label><span>PaddleOCR-VL-1.8 模型</span><select data-paddle="model" data-hymt="model" aria-label="PaddleOCR-VL-1.8 模型"></select></label><label><span>运行设备</span><select data-paddle="device" data-hymt="device" aria-label="运行设备"></select></label><label class="hymt-threads"><span>CPU 线程</span><input data-paddle="threads" data-hymt="threads" type="number" min="0" max="256" title="0 表示自动；CPU 线程也用于 GPU 推理时的辅助计算" aria-label="CPU 线程数"></label><span class="hymt-active-summary" role="status"></span><span class="hymt-option-message" role="status"></span>';
  const model=host.querySelector('[data-paddle=model]'),device=host.querySelector('[data-paddle=device]'),threads=host.querySelector('[data-paddle=threads]'),message=host.querySelector('.hymt-option-message'),summary=host.querySelector('.hymt-active-summary');let data=info,busy=false,request=0;
  const lock=value=>{for(const field of [model,device,threads])field.disabled=value;};
  function devices(gguf,current){
   const values=gguf?(data.devices||[]).filter(d=>d.id==='cpu'||d.id.startsWith('Vulkan')):[{id:'cpu',name:'CPU'},{id:'cuda',name:'NVIDIA GPU · CUDA'}];
   if(!values.some(d=>d.id==='cpu'))values.unshift({id:'cpu',name:'CPU'});
   if(gguf&&!values.some(d=>d.id!=='cpu'))values.push({id:'Vulkan0',name:'Vulkan'});
   device.replaceChildren(...values.map(d=>new Option(d.id==='cpu'?'CPU':d.id==='cuda'?d.name:'GPU · '+d.name,d.id)));
   const preferred=gguf&&current==='cuda'?'Vulkan0':!gguf&&current?.startsWith('Vulkan')?'cuda':current;
   if(preferred&&![...device.options].some(o=>o.value===preferred)){const option=new Option(preferred,preferred);option.disabled=true;device.append(option);}device.value=preferred||'cpu';
  }
  function update(value){
   if(!value?.models)return;data=value;
   model.replaceChildren(...value.models.map(m=>{const caption=m.id==='bf16'?'0.9B · BF16 · Safetensors':'0.9B · '+(m.quantization||m.name.split(' · ').at(-1))+' · GGUF';const option=new Option(caption,m.id);option.title=m.name;option.disabled=!m.installed||m.available===false;option.dataset.installed=String(Boolean(m.installed));return option}));model.value=value.selected_model||'bf16';model.dataset.installed=model.selectedOptions[0]?.dataset.installed||'false';
   devices(model.value.startsWith('gguf-'),value.selected_device);threads.value=value.cpu_threads??0;
   model.title=model.selectedOptions[0]?.title||model.selectedOptions[0]?.textContent||'';device.title=device.selectedOptions[0]?.textContent||'';lock(busy);
  }
  async function state(){try{const states=await invoke('model_states');const text={unloaded:'未加载',loading:'正在加载',loaded:'已加载',running:'识别中'}[states.paddleocr||'unloaded'];summary.textContent=window.PaperBridgeI18n?.t(text)||text;summary.dataset.state=states.paddleocr||'unloaded';}catch{}}
  async function save(event){
   if(busy)return;busy=true;message.textContent='';if(event.target===model)devices(model.value.startsWith('gguf-'),device.value);lock(true);
   const token=++request,values={paddleocr_vl_model_id:model.value,paddleocr_vl_device:device.value,paddleocr_vl_cpu_threads:Number(threads.value)};
   try{await invoke('save_settings',{values});const inventory=await invoke('model_inventory');if(token===request){update(inventory.paddleocr_info);window.dispatchEvent(new CustomEvent('paddleocr-options-updated',{detail:inventory}));}window.notifyUser?.('待用配置已保存',{level:'info',key:'paddleocr-selection'});}
   catch(error){if(token===request)message.textContent=String(error);}
   finally{busy=false;lock(false);}
  }
  for(const field of [model,device,threads])field.addEventListener('change',save);
  const instance={update,state};host._paddleOptions=instance;instances.add(instance);update(info);state();
 }
 window.PaperBridgePaddleOptions={mount};
 window.__TAURI__.event?.listen('model-state-changed',()=>{for(const instance of instances)instance.state();});
 window.addEventListener('paperbridge-language-changed',()=>{for(const instance of instances)instance.state();});
})();
