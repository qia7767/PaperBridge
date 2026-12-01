// Pointer-captured handles also work in WebViews without HTML drag/drop support.
(()=>{
 const grip='<svg viewBox="0 0 16 24" aria-hidden="true"><circle cx="5" cy="6" r="1.4"/><circle cx="11" cy="6" r="1.4"/><circle cx="5" cy="12" r="1.4"/><circle cx="11" cy="12" r="1.4"/><circle cx="5" cy="18" r="1.4"/><circle cx="11" cy="18" r="1.4"/></svg>';
 function bind(handle,{row,selector,onDrop,onStep}){
  let drag=null;
  const clear=()=>document.querySelectorAll('.sort-before,.sort-after').forEach(e=>e.classList.remove('sort-before','sort-after'));
  function finish(e,cancel=false){
   if(!drag||e.pointerId!==undefined&&e.pointerId!==drag.pointerId)return;
   const d=drag;drag=null;clear();row.classList.remove('sort-dragging');d.ghost?.remove();document.body.classList.remove('sort-active');window.removeEventListener('keydown',escape);
   if(handle.hasPointerCapture?.(d.pointerId))handle.releasePointerCapture(d.pointerId);
   if(!cancel&&d.active&&d.target)onDrop(d.target,d.after);
  }
  const escape=e=>{if(e.key==='Escape'){e.preventDefault();finish(e,true)}};
  handle.addEventListener('pointerdown',e=>{
   if(e.button!==0||handle.disabled)return;e.preventDefault();e.stopPropagation();drag={pointerId:e.pointerId,startX:e.clientX,startY:e.clientY,active:false,target:null};handle.setPointerCapture(e.pointerId);window.addEventListener('keydown',escape);
  });
  handle.addEventListener('pointermove',e=>{
   if(!drag||e.pointerId!==drag.pointerId)return;
   if(!drag.active&&Math.hypot(e.clientX-drag.startX,e.clientY-drag.startY)<4)return;e.preventDefault();
   if(!drag.active){drag.active=true;row.classList.add('sort-dragging');document.body.classList.add('sort-active');drag.ghost=document.createElement('div');drag.ghost.className='sort-ghost';drag.ghost.setAttribute('data-i18n-ignore','');drag.ghost.textContent=row.dataset.dragLabel||row.textContent.slice(0,60);document.body.append(drag.ghost)}
   drag.ghost.style.left=(e.clientX+12)+'px';drag.ghost.style.top=(e.clientY+12)+'px';clear();const target=document.elementFromPoint(e.clientX,e.clientY)?.closest(selector);
   drag.target=target&&target!==row&&target.parentElement===row.parentElement&&target.dataset.sortFixed!=='true'?target:null;
   if(drag.target){const r=target.getBoundingClientRect();drag.after=e.clientY>r.top+r.height/2;target.classList.add(drag.after?'sort-after':'sort-before')}
   let scroller=row.parentElement;while(scroller&&scroller.scrollHeight<=scroller.clientHeight)scroller=scroller.parentElement;
   if(scroller){const r=scroller.getBoundingClientRect();if(e.clientY<r.top+28)scroller.scrollTop-=16;else if(e.clientY>r.bottom-28)scroller.scrollTop+=16}
  });
  handle.addEventListener('pointerup',e=>finish(e));handle.addEventListener('pointercancel',e=>finish(e,true));handle.addEventListener('lostpointercapture',e=>finish(e,true));
  handle.addEventListener('keydown',e=>{if(onStep&&['ArrowUp','ArrowDown'].includes(e.key)){e.preventDefault();onStep(e.key==='ArrowUp'?-1:1)}});
 }
 window.PaperBridgeDragSort={bind,grip};
})();
