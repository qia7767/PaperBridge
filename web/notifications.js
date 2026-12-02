// Shared lifecycle for popup notices and the main notification dock.
window.PaperBridgeNoticeTimer=function(element,duration,onDismiss){
 let remaining=duration,start=null,timer,fade,ended=false;const paused=new Set();
 function stop(){clearTimeout(timer);remaining=Math.max(0,remaining-(start!==null?performance.now()-start:0));start=null;}
 function resume(){if(ended||paused.size||duration<=0)return;clearTimeout(timer);start=performance.now();timer=setTimeout(dismiss,remaining);}
 function enter(reason){stop();paused.add(reason)}function leave(reason){paused.delete(reason);resume()}
 const mouseEnter=()=>enter('pointer'),mouseLeave=()=>leave('pointer'),focusIn=()=>enter('focus'),focusOut=e=>{if(!element.contains(e.relatedTarget))leave('focus')};
 function dispose(){stop();clearTimeout(fade);element.removeEventListener('mouseenter',mouseEnter);element.removeEventListener('mouseleave',mouseLeave);element.removeEventListener('focusin',focusIn);element.removeEventListener('focusout',focusOut);}
 function dismiss(){if(ended)return;ended=true;dispose();element.classList.add('fade-out');fade=setTimeout(onDismiss,450);}
 element.addEventListener('mouseenter',mouseEnter);element.addEventListener('mouseleave',mouseLeave);element.addEventListener('focusin',focusIn);element.addEventListener('focusout',focusOut);resume();return{dismiss,cancel:dispose};
};
(function(){
 const dock=document.querySelector('#toastDock');
 window.notifyUser=function(message,{level='info',detail='',forward=false,duration=5000,key='',loading=false}={}){
  if(!dock)return;
  if(key)for(const existing of [...dock.children])if(existing.dataset.noticeKey===key){existing._cancelToastTimer?.();existing.remove();}
  const dialogs=document.querySelectorAll('dialog:modal');const target=dialogs.length?dialogs[dialogs.length-1]:document.body;if(dock.parentElement!==target)target.append(dock);
  const toast=document.createElement('div');toast.className=`toast ${level}`;toast.setAttribute('role',level==='error'?'alert':'status');if(key)toast.dataset.noticeKey=key;
  const close=document.createElement('button');close.className='toast-close';close.type='button';close.setAttribute('aria-label','关闭提示');close.innerHTML=window.PaperBridgeIcons.close;
  const title=document.createElement('div');title.className='toast-title';title.textContent=String(message);toast.append(close,title);
  if(loading){toast.setAttribute("aria-busy","true");const spinner=document.createElement("span");spinner.className="toast-loading-spinner";spinner.setAttribute("aria-hidden","true");title.prepend(spinner)}
  if(detail){const info=document.createElement('div');info.className='toast-detail';info.textContent=String(detail);toast.append(info)}
  dock.append(toast);while(dock.children.length>4){dock.firstElementChild._cancelToastTimer?.();dock.firstElementChild.remove();}
  const lifecycle=window.PaperBridgeNoticeTimer(toast,loading?0:duration>0&&level==='error'?Math.max(duration,8000):duration,()=>toast.remove());toast._cancelToastTimer=lifecycle.cancel;const dismiss=lifecycle.dismiss;close.addEventListener('click',dismiss);
  return {dismiss};

 };
 window.dismissUserNotice=key=>{for(const el of [...(dock?.children||[])])if(el.dataset.noticeKey===key){el._cancelToastTimer?.();el.remove()}};
 let backgroundNotice=null;
 const showBackground=()=>{if(!backgroundNotice||document.hidden)return;const value=backgroundNotice;backgroundNotice=null;window.notifyUser(value.paused?'下载已暂停，进度保留在后台':'下载与安装将在后台继续',{level:'info',key:'download-background',detail:value.target||'可重新打开模型管理查看进度'});};
 window.__TAURI__?.event?.listen('download-background',event=>{backgroundNotice=event.payload;showBackground();});
 for(const dialog of document.querySelectorAll('dialog'))dialog.addEventListener('close',()=>{if(dock&&dialog.contains(dock))document.body.append(dock)});
 document.addEventListener('visibilitychange',showBackground);window.addEventListener('focus',showBackground);
})();
