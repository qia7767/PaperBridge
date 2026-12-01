(function(){
 const dock=document.querySelector('#toastDock');
 window.notifyUser=function(message,{level='info',detail='',forward=false,duration=3600,key='',loading=false}={}){
  if(!dock)return;
  if(key)for(const existing of [...dock.children])if(existing.dataset.noticeKey===key){existing._cancelToastTimer?.();existing.remove();}
  const dialogs=document.querySelectorAll('dialog:modal');const target=dialogs.length?dialogs[dialogs.length-1]:document.body;if(dock.parentElement!==target)target.append(dock);
  const toast=document.createElement('div');toast.className=`toast ${level}`;toast.setAttribute('role',level==='error'?'alert':'status');if(key)toast.dataset.noticeKey=key;
  const close=document.createElement('button');close.className='toast-close';close.type='button';close.setAttribute('aria-label','关闭提示');close.innerHTML=window.PaperBridgeIcons.close;
  const title=document.createElement('div');title.className='toast-title';title.textContent=String(message);toast.append(close,title);
  if(loading){toast.setAttribute("aria-busy","true");const spinner=document.createElement("span");spinner.className="toast-loading-spinner";spinner.setAttribute("aria-hidden","true");title.prepend(spinner)}
  if(detail){const info=document.createElement('div');info.className='toast-detail';info.textContent=String(detail);toast.append(info)}
  dock.append(toast);while(dock.children.length>4)dock.firstElementChild.remove();
  let timer;toast._cancelToastTimer=()=>clearTimeout(timer);const dismiss=()=>{if(toast.classList.contains('fade-out'))return;clearTimeout(timer);toast.classList.add('fade-out');timer=setTimeout(()=>toast.remove(),450)};close.addEventListener('click',dismiss);if(duration>0&&!loading)timer=setTimeout(dismiss,level==='error'?Math.max(duration,6500):duration);
  return {dismiss};

 };
 window.dismissUserNotice=key=>{for(const el of [...(dock?.children||[])])if(el.dataset.noticeKey===key){el._cancelToastTimer?.();el.remove()}};
 let backgroundNotice=null;
 const showBackground=()=>{if(!backgroundNotice||document.hidden)return;const value=backgroundNotice;backgroundNotice=null;window.notifyUser(value.paused?'下载已暂停，进度保留在后台':'下载与安装将在后台继续',{level:'info',key:'download-background',detail:value.target||'可重新打开模型管理查看进度'});};
 window.__TAURI__?.event?.listen('download-background',event=>{backgroundNotice=event.payload;showBackground();});
 for(const dialog of document.querySelectorAll('dialog'))dialog.addEventListener('close',()=>{if(dock&&dialog.contains(dock))document.body.append(dock)});
 document.addEventListener('visibilitychange',showBackground);window.addEventListener('focus',showBackground);
})();
