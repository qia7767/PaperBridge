// Route explicit app copies through the native clipboard so listeners can exclude them.
document.addEventListener('copy',e=>{
 const el=document.activeElement;let text='';
 if(el instanceof HTMLInputElement&&el.type==='password')return;
 if(el instanceof HTMLTextAreaElement||el instanceof HTMLInputElement){if(typeof el.selectionStart==='number')text=el.value.slice(el.selectionStart,el.selectionEnd);}
 else text=window.getSelection()?.toString()||'';
 if(!text)return;e.preventDefault();window.__TAURI__.core.invoke('copy_text',{text}).catch(()=>{});
});
