(function(){
 const toggle=$('watch-clipboard');let enabled=false,timer=null,epoch=0,interval=500,polling=false;
 const options=()=>({engine:engine.value,ocr_engine:ocrEngine.value,source:source.value,target:target.value,client_revision:revision});
 function render(){window.PaperBridgeResultOptions?.patch({clipboard:enabled});toggle.setAttribute('aria-pressed',String(enabled));toggle.setAttribute('aria-label',enabled?'停止监听剪贴板':'监听剪贴板');toggle.title=enabled?'停止监听剪贴板':'监听剪贴板中的文字和图片；忽略本程序复制的内容';}
 function schedule(){clearTimeout(timer);if(enabled&&!closed)timer=setTimeout(poll,interval);}
 async function poll(){if(polling){schedule();return;}if(!enabled||closed)return;const ticket=epoch;polling=true;try{const state=await invoke('result_poll_clipboard',{options:options()});if(ticket!==epoch)return;enabled=state.enabled;interval=state.interval||interval;render();}catch(e){/* Busy clipboards are retried on the next tick. */}finally{polling=false;schedule();}}
 toggle.onclick=async()=>{const ticket=++epoch;toggle.disabled=true;clearTimeout(timer);try{const state=await invoke('result_watch_clipboard',{enabled:!enabled});if(ticket!==epoch)return;enabled=state.enabled;interval=state.interval||500;render();schedule();}catch(e){status(String(e),true)}finally{toggle.disabled=false;}};
 window.__TAURI__.event.listen('clipboard-watch-state',e=>{if(closed||!payload||e.payload?.id!==payload.id)return;++epoch;enabled=e.payload.enabled===true;render();schedule();});
 window.__TAURI__.event.listen('clipboard-watch-settings',e=>{interval=e.payload.interval||500;schedule();});
 window.addEventListener('result-options-ready',e=>{if(e.detail.clipboard===true&&!['dynamic','ocr_only'].includes(payload?.mode))toggle.click()});
 window.addEventListener('pagehide',()=>{enabled=false;++epoch;clearTimeout(timer);});
 input.addEventListener('paste',async e=>{
  const file=[...(e.clipboardData?.items||[])].find(item=>item.kind==='file'&&item.type.startsWith('image/'))?.getAsFile();
  if(!file||payload?.mode==='dynamic')return;e.preventDefault();
  if(file.size>36_000_000){status('图片过大，请缩小后粘贴',true);return;}
  const version=revision;try{const data=await new Promise((resolve,reject)=>{const reader=new FileReader();reader.onload=()=>resolve(reader.result);reader.onerror=()=>reject(Error('无法读取剪贴板图片'));reader.readAsDataURL(file)});
   if(closed||revision!==version)return;setOCRWaiting(true);await invoke('result_paste_image',{data,options:options()});
  }catch(e){if(revision===version){setOCRWaiting(false);status(String(e),true)}}
 });render();
})();
