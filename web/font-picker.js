// Editable font combobox. The hidden select remains the committed settings value.
const fontRecentKey='paperbridge.recent-fonts.v1';
let fontPickerSequence=0;
function fontPicker(select){
 if(!select.parentNode||select.closest('.language-picker'))return;
 const tr=s=>window.PaperBridgeI18n?.t(s)||s,fold=s=>s.normalize('NFKC').toLocaleLowerCase().replace(/[\s_-]+/g,'');
 const wrapper=document.createElement('div');wrapper.className='language-picker plain-picker font-picker';
 select.before(wrapper);wrapper.append(select);select.hidden=true;select.tabIndex=-1;select.setAttribute('aria-hidden','true');
 const box=document.createElement('div');box.className='font-combobox';
 const input=document.createElement('input');input.type='text';input.className='font-search';input.id=select.id+'-search';input.autocomplete='off';input.spellcheck=false;
 input.setAttribute('role','combobox');input.setAttribute('aria-autocomplete','list');input.setAttribute('aria-haspopup','listbox');input.setAttribute('aria-expanded','false');
 const toggle=document.createElement('button');toggle.type='button';toggle.className='language-trigger font-toggle';toggle.tabIndex=-1;toggle.innerHTML='<span class="language-chevron" aria-hidden="true"></span>';
 const list=document.createElement('div');list.className='language-options font-options';list.id='font-list-'+(++fontPickerSequence);list.setAttribute('role','listbox');list.hidden=true;
 input.setAttribute('aria-controls',list.id);box.append(input,toggle);wrapper.append(box,list);select.closest('label')?.setAttribute('for',input.id);
 let choices=[],items=[],active=-1,rendered=0,query='',editing=false,composing=false;
 function recent(){try{const value=JSON.parse(localStorage.getItem(fontRecentKey)||'[]');return Array.isArray(value)?[...new Set(value.filter(x=>typeof x==='string'&&x.length<=200))].slice(0,8):[]}catch{return[]}}
 function remember(value){if(!value)return;try{localStorage.setItem(fontRecentKey,JSON.stringify([value,...recent().filter(v=>v!==value)].slice(0,8)))}catch{}}
 function forget(value){try{localStorage.setItem(fontRecentKey,JSON.stringify(recent().filter(v=>v!==value)))}catch{}render();position();}
 function sync(){
  choices=[...select.options].filter(o=>!o.disabled).map(o=>({value:o.value,label:o.value||tr('跟随系统字体'),key:fold(o.value||tr('跟随系统字体'))}));
  input.disabled=toggle.disabled=select.disabled;input.placeholder=tr('输入字体名称');input.title=tr('输入字体名称，按 Enter 或 Tab 选择最接近的匹配字体');input.setAttribute('aria-label',tr('字体'));toggle.setAttribute('aria-label',tr('展开字体列表'));
  if(!editing){input.value=choices.find(o=>o.value===select.value)?.label||select.value;input.removeAttribute('aria-invalid');input.removeAttribute('data-font-editing');}
  if(!list.hidden)render();
 }
 function distance(a,b,limit){
  if(Math.abs(a.length-b.length)>limit)return limit+1;
  let previous=Array.from({length:b.length+1},(_,i)=>i);
  for(let i=1;i<=a.length;i++){const row=[i];let best=i;for(let j=1;j<=b.length;j++){row[j]=Math.min(row[j-1]+1,previous[j]+1,previous[j-1]+(a[i-1]===b[j-1]?0:1));best=Math.min(best,row[j]);}if(best>limit)return limit+1;previous=row;}
  return previous[b.length];
 }
 function matching(){
  const key=fold(query);if(!key)return choices;
  const history=recent(),ranked=[];
  for(const choice of choices){const at=choice.key.indexOf(key);if(at>=0)ranked.push({...choice,rank:choice.key===key?0:at===0?1:2,at});}
  if(!ranked.length&&key.length>=3){const limit=Math.min(3,Math.max(1,Math.floor(key.length/4)));for(const choice of choices){if(!choice.value)continue;const score=Math.min(distance(key,choice.key,limit),distance(key,choice.key.slice(0,key.length),limit));if(score<=limit)ranked.push({...choice,rank:3,at:score});}}
  const recentRank=v=>{const i=history.indexOf(v);return i<0?99:i};
  return ranked.sort((a,b)=>a.rank-b.rank||a.at-b.at||recentRank(a.value)-recentRank(b.value)||a.label.localeCompare(b.label));
 }
 function position(){
  const rect=box.getBoundingClientRect(),width=Math.min(rect.width,innerWidth-16),below=innerHeight-rect.bottom-8,above=rect.top-8,up=below<160&&above>below;
  list.style.width=list.style.minWidth=width+'px';list.style.maxHeight=Math.min(320,Math.max(60,up?above:below))+'px';list.style.left=Math.max(8,Math.min(innerWidth-width-8,rect.left))+'px';list.style.top=up?'auto':rect.bottom+4+'px';list.style.bottom=up?innerHeight-rect.top+4+'px':'auto';
  close.bounds=box.getBoundingClientRect();
 }
 function highlight(scroll=false){
  list.querySelectorAll('[role=option]').forEach(e=>{const selected=Number(e.dataset.index)===active;e.setAttribute('aria-selected',String(selected));e.parentElement.classList.toggle('font-row-active',selected);});
  const item=list.querySelector('[data-index="'+active+'"]');if(item){input.setAttribute('aria-activedescendant',item.id);if(scroll)item.scrollIntoView({block:'nearest'});}else input.removeAttribute('aria-activedescendant');
 }
 function appendBatch(){
  const end=Math.min(items.length,rendered+60);
  for(let i=rendered;i<end;i++){
   const item=items[i];if(item.group&&(i===0||items[i-1].group!==item.group)){const heading=document.createElement('div');heading.className='language-group-heading';heading.textContent=tr(item.group);list.append(heading);}
   const row=document.createElement('div');row.className='font-option-row';row.setAttribute('role','presentation');
   const option=document.createElement('button');option.type='button';option.tabIndex=-1;option.className='language-option';option.id=list.id+'-'+i;option.dataset.index=i;option.dataset.value=item.value;option.setAttribute('role','option');
   const name=document.createElement('span');name.className='font-option-name';name.textContent=item.label;if(item.value)name.style.fontFamily=JSON.stringify(item.value);option.append(name);
   option.addEventListener('pointerdown',e=>e.preventDefault());option.addEventListener('click',()=>commit(item));row.append(option);
   if(item.recent){const remove=document.createElement('button');remove.type='button';remove.tabIndex=-1;remove.className='font-recent-remove';remove.dataset.font=item.value;remove.setAttribute('aria-label',tr('从最近使用中移除字体：{0}').replace('{0}',()=>item.value));remove.innerHTML='<svg viewBox="0 0 24 24" aria-hidden="true"><path d="m7 7 10 10M17 7 7 17"/></svg>';remove.addEventListener('pointerdown',e=>e.preventDefault());remove.onclick=e=>{e.preventDefault();e.stopPropagation();forget(item.value);};row.append(remove);}
   list.append(row);
  }
  rendered=end;highlight();
 }
 function render(){
  const matches=matching();
  if(fold(query))items=matches;
  else{const history=recent().map(v=>choices.find(o=>o.value===v)).filter(Boolean),values=new Set(history.map(o=>o.value));items=[...choices.filter(o=>!o.value),...history.map(o=>({...o,group:'最近使用的字体',recent:true})),...choices.filter(o=>o.value&&!values.has(o.value)).map(o=>({...o,group:'所有字体'}))];}
  list.replaceChildren();rendered=0;active=fold(query)?0:Math.max(0,items.findIndex(o=>o.value===select.value));
  if(!items.length){active=-1;const empty=document.createElement('div');empty.className='font-no-match';empty.setAttribute('role','status');empty.textContent=tr('未找到匹配字体');list.append(empty);input.setAttribute('aria-invalid','true');}
  else{input.removeAttribute('aria-invalid');appendBatch();}
  list.scrollTop=0;
 }
 function open(search=''){
  if(select.disabled)return;if(activeLanguagePopup&&activeLanguagePopup!==close)activeLanguagePopup();
  query=search;list.hidden=false;input.setAttribute('aria-expanded','true');toggle.setAttribute('aria-expanded','true');activeLanguagePopup=close;close.anchor=box;render();position();
 }
 function close(){list.hidden=true;input.setAttribute('aria-expanded','false');toggle.setAttribute('aria-expanded','false');input.removeAttribute('aria-activedescendant');editing=false;composing=false;if(activeLanguagePopup===close)activeLanguagePopup=null;sync();}
 function commit(choice){
  if(!choice){close();return;}const changed=select.value!==choice.value;remember(choice.value);select.value=choice.value;close();if(changed)select.dispatchEvent(new Event('change',{bubbles:true}));
 }
 function accept(){const options=matching();commit(items[active]||options[0]);}
 input.addEventListener('focus',()=>input.select());
 input.addEventListener('click',()=>{if(list.hidden)open();});
 input.addEventListener('compositionstart',()=>{composing=true;input.dataset.fontEditing='true';});
 input.addEventListener('compositionend',()=>{composing=false;editing=true;open(input.value);});
 input.addEventListener('input',()=>{editing=true;input.dataset.fontEditing='true';if(!composing)open(input.value);});
 input.addEventListener('keydown',e=>{
  if(composing||e.isComposing||e.keyCode===229)return;
  if(e.key==='ArrowDown'||e.key==='ArrowUp'){
   e.preventDefault();if(list.hidden){open();return;}active=Math.max(0,Math.min(items.length-1,active+(e.key==='ArrowDown'?1:-1)));while(rendered<=active&&rendered<items.length)appendBatch();highlight(true);
  }else if(e.key==='Enter'){e.preventDefault();e.stopPropagation();if(!list.hidden||editing)accept();}
  else if(e.key==='Tab'){if(!list.hidden||editing)accept();}
  else if(e.key==='Escape'&&(!list.hidden||editing)){e.preventDefault();e.stopPropagation();close();input.select();}
 });
 input.addEventListener('blur',()=>{if(editing)accept();else close();});
 toggle.addEventListener('pointerdown',e=>e.preventDefault());toggle.addEventListener('click',()=>{input.focus();if(list.hidden)open();else close();});
 list.addEventListener('scroll',()=>{if(rendered<items.length&&list.scrollTop+list.clientHeight>=list.scrollHeight-80)appendBatch();},{passive:true});
 select.addEventListener('change',()=>{editing=false;sync();});
 const descriptor=Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype,'value');Object.defineProperty(select,'value',{configurable:true,get(){return descriptor.get.call(this)},set(value){descriptor.set.call(this,value);sync();}});
 new MutationObserver(sync).observe(select,{attributes:true,attributeFilter:['disabled'],childList:true,subtree:true,characterData:true});
 select.fontPickerSync=sync;sync();
}
window.addEventListener('paperbridge-language-changed',()=>document.querySelectorAll('.font-picker select').forEach(select=>select.fontPickerSync()));
