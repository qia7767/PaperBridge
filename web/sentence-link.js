// Local, monotonic sentence-group alignment. No text leaves the editor.
(function(){
 const MAX_SEGMENTS=120;
 function split(text,locale){
  let pieces=[];
  try{pieces=[...new Intl.Segmenter(locale==='zht'?'zh-Hant':locale==='auto'?undefined:locale,{granularity:'sentence'}).segment(text)].map(s=>({start:s.index,end:s.index+s.segment.length}));}
  catch{for(const match of text.matchAll(/[^.!?。！？]+(?:[.!?。！？]+["'”’」』）)]*|$)/gu))pieces.push({start:match.index,end:match.index+match[0].length});}
  const trimmed=[];
  for(const piece of pieces){
   const value=text.slice(piece.start,piece.end),left=value.length-value.trimStart().length,right=value.trimEnd().length;
   if(right<=left)continue;
   const item={start:piece.start+left,end:piece.start+right},previous=trimmed.at(-1);
   if(previous&&/\b(?:Fig|Figs|Eq|Eqs|Ref|Refs|Dr|Prof|Mr|Mrs|vs|etc|e\.g|i\.e)\.$/i.test(text.slice(previous.start,previous.end)))previous.end=item.end;
   else trimmed.push(item);
  }
  if(trimmed.length<=MAX_SEGMENTS)return trimmed;
  const step=Math.ceil(trimmed.length/MAX_SEGMENTS),reduced=[];
  for(let i=0;i<trimmed.length;i+=step)reduced.push({start:trimmed[i].start,end:trimmed[Math.min(i+step,trimmed.length)-1].end});
  return reduced;
 }
 function align(source,target,sourceLocale='en',targetLocale='zh'){
  if(!source.trim()||!target.trim())return [];
  if(source.length>100000||target.length>100000)return[{source:[0,source.length],target:[0,target.length]}];
  const a=split(source,sourceLocale),b=split(target,targetLocale),n=a.length,m=b.length;
  if(!n||!m)return [];
  const compact=text=>text.replace(/\s/gu,'').length;
  const ratio=Math.max(.05,Math.min(20,compact(target)/Math.max(1,compact(source))));
  function groups(text,units){return units.map((_,i)=>[1,2].map(count=>{
   if(i+count>units.length)return null;
   const range=[units[i].start,units[i+count-1].end],value=text.slice(...range);
   return{range,length:compact(value),numbers:new Set((value.match(/\d+(?:[.,]\d+)*/g)||[]).map(s=>s.replace(/,(?=\d{3}(?:\D|$))/g,''))),paragraph:/\n\s*\n/.test(value)};
  }));}
  const ag=groups(source,a),bg=groups(target,b),width=m+1,cost=new Float64Array((n+1)*width).fill(Infinity),back=new Array(cost.length);cost[0]=0;
  const steps=[[1,1],[1,2],[2,1],[2,2],[1,0],[0,1]];
  for(let i=0;i<=n;i++)for(let j=0;j<=m;j++){
   const at=i*width+j;if(!Number.isFinite(cost[at]))continue;
   for(const [x,y] of steps){
    if(i+x>n||j+y>m)continue;
    let extra=2.5;
    if(x&&y){
     const s=ag[i][x-1],t=bg[j][y-1],union=new Set([...s.numbers,...t.numbers]);let shared=0;
     for(const number of s.numbers)if(t.numbers.has(number))shared++;
     extra=Math.abs(Math.log((t.length+8)/(s.length*ratio+8)))+(.85*(union.size-shared)/Math.max(1,union.size))+.24*(x+y-2)+(s.paragraph!==t.paragraph?.35:0);
    }
    const next=(i+x)*width+j+y,value=cost[at]+extra;
    if(value<cost[next]){cost[next]=value;back[next]=[i,j,x,y];}
   }
  }
  const result=[];let i=n,j=m;
  while(i||j){const step=back[i*width+j];if(!step)break;const [oldI,oldJ,x,y]=step;
   result.push({source:x?ag[oldI][x-1].range:null,target:y?bg[oldJ][y-1].range:null});i=oldI;j=oldJ;
  }
  return result.reverse();
 }
 function mount(source,target,sourceLanguage,targetLanguage){
  if(!source||!target)return;
  const editors=[source,target],panes=[];
  let pairs=[],texts=['',''],key='',active=null,dirty=false,enabled=true,settingsVersion=0,preferences={};
  const value=el=>el instanceof HTMLTextAreaElement?el.value:el.classList.contains('empty')?'':el.textContent;
  function measure(pane){
   const el=pane.editor,style=getComputedStyle(el),mirror=pane.mirror;
   for(const name of ['fontFamily','fontSize','fontWeight','fontStyle','fontStretch','fontVariant','fontFeatureSettings','fontVariationSettings','fontKerning','fontOpticalSizing','letterSpacing','wordSpacing','textIndent','textTransform','textAlign','direction','tabSize','whiteSpace','overflowWrap','wordBreak','lineBreak','paddingTop','paddingRight','paddingBottom','paddingLeft'])mirror.style[name]=style[name];
   // A serialized pixel line-height rounds differently from the textarea's
   // unitless line-height at fractional font sizes. That error accumulates as
   // the document gets longer. Keep the multiplier used by our reading panes.
   const fontSize=parseFloat(style.fontSize),lineHeight=parseFloat(style.lineHeight);
   mirror.style.lineHeight=Number.isFinite(lineHeight)&&fontSize?String(lineHeight/fontSize):style.lineHeight;
   // clientWidth rounds to integer CSS pixels; retain the fractional width but
   // subtract exactly the space occupied by the native scrollbar and borders.
   const width=parseFloat(style.width)-(el.offsetWidth-el.clientWidth);
   mirror.style.width=(Number.isFinite(width)?width:el.clientWidth)+'px';mirror.style.height=el.clientHeight+'px';
   pane.content.style.transform=`translate(${-el.scrollLeft}px,${-el.scrollTop}px)`;
  }
  function clear(){active=null;for(const pane of panes)pane.content.replaceChildren();}
  function rebuild(){
   const next=editors.map(value),signature=JSON.stringify([...next,sourceLanguage?.value,targetLanguage?.value]);
   if(signature===key)return;
   key=signature;texts=next;clear();
   if(texts[0].trim()&&texts[1].trim())pairs=dirty?[]:align(...texts,sourceLanguage?.value,targetLanguage?.value);
   else{const index=texts[0].trim()?0:1;pairs=split(texts[index],index?targetLanguage?.value:sourceLanguage?.value).map(s=>({source:index?null:[s.start,s.end],target:index?[s.start,s.end]:null}))}
  }
  // Defer alignment until a reading click, keeping OCR/translation updates cheap.
  function schedule(){clear();key='';}
  function render(pane,index,range){
   pane.content.replaceChildren();if(!range)return;
   const mark=document.createElement('mark');mark.textContent=texts[index].slice(...range);mark.className='sentence-match';
   pane.content.append(document.createTextNode(texts[index].slice(0,range[0])),mark,document.createTextNode(texts[index].slice(range[1])+'\n'));
   measure(pane);
  }
  function show(index,offset){
   rebuild();if(!enabled||(dirty&&texts[0].trim()&&texts[1].trim()))return;
   const side=index?'target':'source';let pair=pairs.find(p=>p[side]&&offset>=p[side][0]&&offset<p[side][1]);
   if(!pair)pair=pairs.find(p=>p[side]&&offset<=p[side][0]);
   if(!pair){clear();return;}active=pair;
   panes.forEach((pane,i)=>render(pane,i,pair[i?'target':'source']));
   const other=panes[1-index],mark=other.content.querySelector('mark');
   if(mark){const box=other.editor.getBoundingClientRect(),bounds=mark.getBoundingClientRect();
    if(bounds.top<box.top||bounds.bottom>box.bottom){other.editor.scrollTop+=bounds.top-box.top-other.editor.clientHeight*.25;measure(other);}
   }
  }
  function pointerOffset(el,event){
   if(el instanceof HTMLTextAreaElement)return el.selectionStart;
   const range=document.caretRangeFromPoint?.(event.clientX,event.clientY);
   if(!range||!el.contains(range.startContainer))return null;
   const before=document.createRange();before.selectNodeContents(el);before.setEnd(range.startContainer,range.startOffset);return before.toString().length;
  }
  editors.forEach((editor,index)=>{
   const shell=document.createElement('div');shell.className='sentence-editor-shell';editor.before(shell);shell.append(editor);
   const mirror=document.createElement('div'),content=document.createElement('div');mirror.className='sentence-mirror';mirror.setAttribute('aria-hidden','true');mirror.setAttribute('data-i18n-ignore','');content.className='sentence-mirror-content';mirror.append(content);shell.prepend(mirror);editor.classList.add('sentence-editor');
   const pane={editor,mirror,content};panes.push(pane);
   if(editor instanceof HTMLTextAreaElement){
    const descriptor=Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype,'value');
    Object.defineProperty(editor,'value',{configurable:true,get(){return descriptor.get.call(this)},set(text){descriptor.set.call(this,text);dirty=index===0;key='';schedule();}});
   }else new MutationObserver(()=>{dirty=false;key='';schedule();}).observe(editor,{subtree:true,childList:true,characterData:true,attributes:true,attributeFilter:['class']});
   editor.addEventListener('input',()=>{dirty=index===0;key='';schedule();});
   editor.addEventListener('pointerup',event=>{if(event.button!==0)return;const offset=pointerOffset(editor,event);if(offset!==null)show(index,offset);});
   editor.addEventListener('keyup',event=>{if(/^(Arrow|Home|End)/.test(event.key)&&editor instanceof HTMLTextAreaElement)show(index,editor.selectionStart);});
   editor.addEventListener('scroll',()=>measure(pane),{passive:true});
   new ResizeObserver(()=>measure(pane)).observe(editor);
  });
  for(const language of [sourceLanguage,targetLanguage])language?.addEventListener('change',()=>{dirty=true;key='';schedule();});
  window.addEventListener('paperbridge-language-changed',()=>panes.forEach(measure));
  window.addEventListener('resize',()=>panes.forEach(measure));
  function configure(config){
   preferences={...preferences,...config};
   const popup=document.querySelector('.result-main'),kind=document.body.dataset.resultMode==='ocr_only'?'ocr_only':document.body.dataset.resultMode==='dynamic'?'dynamic':'translation';
   const selected=popup&&window.PaperBridgePopupStyle?PaperBridgePopupStyle.fromSettings(preferences)[kind]:preferences;
   if(typeof selected?.sentence_highlight_enabled==='boolean')enabled=selected.sentence_highlight_enabled;
   const color=selected?.sentence_highlight_color;
   if(/^#[\da-f]{6}$/i.test(color||''))(popup||document.documentElement).style.setProperty('--sentence-highlight-rgb',[1,3,5].map(i=>parseInt(color.slice(i,i+2),16)).join(','));
   if(!enabled)clear();
  }
  const appearance=new MutationObserver(()=>{if(active)panes.forEach(measure)}),ancestors=new Set();
  for(const editor of editors)for(let node=editor;node;node=node.parentElement)ancestors.add(node);
  for(const node of ancestors)appearance.observe(node,{attributes:true,attributeFilter:['style','class','data-theme']});
  document.fonts?.ready.then(()=>panes.forEach(measure));
  document.fonts?.addEventListener('loadingdone',()=>{if(active)panes.forEach(measure)});
  window.__TAURI__?.event?.listen('result-settings',event=>{settingsVersion++;configure(event.payload);});
  if(document.querySelector('.result-main'))new MutationObserver(()=>configure({})).observe(document.body,{attributes:true,attributeFilter:['data-result-mode']});
  window.PaperBridgeSettings.read().then(config=>{if(!settingsVersion)configure(config);}).catch(()=>{});
  schedule();
  return{clear,configure,refresh:()=>{dirty=false;key='';rebuild();},get active(){return active;}};
 }
 window.PaperBridgeSentenceLink={split,align,mount,configure:config=>window.PaperBridgeSentenceLink.editor?.configure(config)};
 if(typeof document!=='undefined'){
  const init=()=>{const main=document.getElementById('input');window.PaperBridgeSentenceLink.editor=main?mount(main,document.getElementById('output'),document.getElementById('source'),document.getElementById('target')):mount(document.getElementById('source-text'),document.getElementById('translated-text'),document.getElementById('source-language'),document.getElementById('target-language'));};
  if(document.readyState==='loading')document.addEventListener('DOMContentLoaded',init,{once:true});else init();
 }
})();
