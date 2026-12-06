// Theme-aware replacement for native browser title bubbles. Only hovered titles
// are suppressed; app-owned text stays available for localization and updates.
(()=>{
 const tip=document.createElement('div');tip.id='app-tooltip';tip.className='app-tooltip';tip.role='tooltip';tip.setAttribute('data-i18n-ignore','');tip.hidden=true;
 const held=new Map();let pointerOwner=null,focusOwner=null,owner=null,blocked=null,timer;
 const textFor=el=>{
  if(!el)return'';const raw=held.get(el)??el.getAttribute('title')??(el.matches('button')&&!el.textContent.trim()?el.getAttribute('aria-label'):'')??'';
  return el.closest('[data-i18n-ignore]')?raw:window.PaperBridgeI18n?.t(raw)||raw;
 };
 function titleOwner(node){const start=node?.nodeType===1?node:node?.parentElement;if(start?.closest('[role=listbox]'))return null;for(let el=start;el;el=el.parentElement)if(textFor(el).trim())return el;return null;}
 function unlink(){if(!owner)return;const ids=(owner.getAttribute('aria-describedby')||'').split(/\s+/).filter(id=>id&&id!==tip.id);if(ids.length)owner.setAttribute('aria-describedby',ids.join(' '));else owner.removeAttribute('aria-describedby');}
 function hide(){clearTimeout(timer);timer=null;tip.hidden=true;unlink();owner=null;}
 function position(){if(!owner?.isConnected){hide();return;}const rect=owner.getBoundingClientRect();tip.style.maxWidth=Math.max(80,Math.min(320,innerWidth-16))+'px';tip.style.maxHeight=Math.max(40,innerHeight-24)+'px';const w=tip.offsetWidth,h=tip.offsetHeight;tip.style.left=Math.max(8,Math.min(innerWidth-w-8,rect.left+(rect.width-w)/2))+'px';tip.style.top=Math.max(8,rect.bottom+7+h<=innerHeight-8?rect.bottom+7:rect.top-h-7)+'px';}
 function show(el){
  if(!el?.isConnected||el===blocked||!document.hasFocus()||el.getAttribute('aria-expanded')==='true')return;
  const text=textFor(el);if(!text.trim())return;const modal=el.closest('dialog:modal'),host=modal||document.body;if(tip.parentElement!==host)host.append(tip);
  owner=el;tip.textContent=text;tip.hidden=false;const ids=new Set((el.getAttribute('aria-describedby')||'').split(/\s+/).filter(Boolean));ids.add(tip.id);el.setAttribute('aria-describedby',[...ids].join(' '));position();
 }
 function schedule(){const next=pointerOwner||focusOwner;if(next===owner&&!tip.hidden){tip.textContent=textFor(next);position();return;}hide();if(next&&next!==blocked)timer=setTimeout(()=>show(next),420);}
 function restore(el){const text=held.get(el);held.delete(el);if(text)el.setAttribute('title',el.closest('[data-i18n-ignore]')?text:window.PaperBridgeI18n?.t(text)||text);}
 function pointer(node){
  const path=new Set();for(let el=node?.nodeType===1?node:null;el;el=el.parentElement)if(held.has(el)||el.hasAttribute('title'))path.add(el);
  for(const el of held.keys())if(!path.has(el))restore(el);
  for(const el of path){const title=el.getAttribute('title');if(title!==null){held.set(el,title);el.removeAttribute('title');}}
  const next=titleOwner(node);if(next!==pointerOwner){pointerOwner=next;blocked=null;schedule();}
 }
 document.addEventListener('pointerover',e=>pointer(e.target),true);
 document.addEventListener('pointerout',e=>pointer(e.relatedTarget),true);
 document.addEventListener('pointermove',e=>{if(!pointerOwner?.isConnected)pointer(e.target)},true);
 document.addEventListener('pointerdown',()=>{blocked=pointerOwner;hide();},true);
 document.addEventListener('focusin',e=>{focusOwner=e.target.matches?.(':focus-visible')?titleOwner(e.target):null;if(!pointerOwner)schedule();},true);
 document.addEventListener('focusout',()=>{focusOwner=null;if(!pointerOwner)hide();},true);
 document.addEventListener('keydown',e=>{if(e.key==='Escape'&&!tip.hidden){e.preventDefault();e.stopImmediatePropagation();blocked=owner;hide();}},true);
 document.addEventListener('scroll',hide,true);document.addEventListener('wheel',hide,{passive:true,capture:true});window.addEventListener('resize',hide);
 window.addEventListener('blur',()=>{hide();pointerOwner=focusOwner=null;for(const el of [...held.keys()])restore(el);});
 window.addEventListener('paperbridge-language-changed',()=>{if(owner&&!tip.hidden){tip.textContent=textFor(owner);position();}});
 new MutationObserver(records=>{for(const record of records){const el=record.target;if(!held.has(el))continue;const title=el.getAttribute('title');if(title!==null){held.set(el,title);el.removeAttribute('title');if(owner===el&&!tip.hidden){tip.textContent=textFor(el);position();}}}}).observe(document.documentElement,{subtree:true,attributes:true,attributeFilter:['title']});
 window.PaperBridgeTooltip={textFor,hide};
})();
