// PaddleOCR adapts the common local-model editor; settings and model management share it.
(()=>{
 const spec={label:'PaddleOCR-VL-1.8 模型',alias:'paddle',stateKey:'paddleocr',fields:{model:'paddleocr_vl_model_id',device:'paddleocr_vl_device',threads:'paddleocr_vl_cpu_threads'},
  read:()=>window.__TAURI__.core.invoke('paddleocr_options'),
  caption:m=>m.id==='bf16'?'0.9B · BF16 · Safetensors':'0.9B · '+(m.quantization||m.name.split(' · ').at(-1))+' · GGUF',
  devices(id,current,data){const gguf=id.startsWith('gguf-');const values=gguf?(data.devices||[]).filter(d=>d.id==='cpu'||d.id.startsWith('Vulkan')):(data.cuda_devices||data.devices||[]).filter(d=>d.id==='cpu'||d.id==='cuda');
   if(!values.some(d=>d.id==='cpu'))values.unshift({id:'cpu',name:'CPU'});if(gguf&&!values.some(d=>d.id!=='cpu'))values.push({id:'Vulkan0',name:'Vulkan'});
   if(!gguf&&!values.some(d=>d.id==='cuda'))values.push({id:'cuda',name:'NVIDIA · CUDA'});
   return{values,selected:gguf&&current==='cuda'?'Vulkan0':!gguf&&current?.startsWith('Vulkan')?'cuda':current};},
  saved:info=>window.dispatchEvent(new CustomEvent('paddleocr-options-updated',{detail:info}))};
 const mount=(host,info)=>window.PaperBridgeLocalModelOptions.mount(host,info,spec);
 window.PaperBridgePaddleOptions={mount,settled:()=>window.PaperBridgeLocalModelOptions.settled()};
 window.PaperBridgeLocalModelOptions.registerSettingsRenderer('paddle',{mount:host=>mount(host)});
})();
