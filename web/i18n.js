// Localize application-owned labels. Translation text, editable values and user names are excluded.
(function(){
 const messages=window.PAPERBRIDGE_MESSAGES||{},attributes=['title','aria-label','placeholder','alt','label'];
 const locales={zh:'zh-CN',zht:'zh-Hant',en:'en',ja:'ja'},reverse=new Map(),textBindings=new WeakMap(),attributeBindings=new WeakMap();
 let language='zh',scheduled=false,revision=0,initialized=false;const dirty=new Set();
 const normalize=value=>({en:'en',ja:'ja',zh:'zh',zht:'zht','zh-CN':'zh','zh-Hans':'zh','zh-TW':'zht','zh-Hant':'zht'}[value]||'zh');
 for(const [key,values]of Object.entries(messages))for(const value of Object.values(values))if(typeof value==='string'&&!reverse.has(value))reverse.set(value,key);
 const escape=s=>s.replace(/[.*+?^${}()|[\]\\]/g,'\\$&');
 const patterns=Object.keys(messages).filter(k=>k!=='{0}-译文.docx'&&/\{\d+\}/.test(k)).map(key=>{const slots=[];let pos=0,source='^';for(const m of key.matchAll(/\{(\d+)\}/g)){source+=escape(key.slice(pos,m.index))+'([\\s\\S]*?)';slots.push(Number(m[1]));pos=m.index+m[0].length;}return{key,slots,regex:new RegExp(source+escape(key.slice(pos))+'$')};}).sort((a,b)=>b.key.length-a.key.length);
 function translate(value,depth=0){
  const text=String(value??''),trim=text.trim(),leading=text.slice(0,text.indexOf(trim)),trailing=text.slice(text.indexOf(trim)+trim.length);
  const key=Object.hasOwn(messages,trim)?trim:reverse.get(trim);
  if(key)return leading+(language==='zh'?key:messages[key][language]||key)+trailing;
  if(!/\p{Script=Han}/u.test(trim))return text;
  for(const p of patterns){const match=p.regex.exec(trim);if(!match)continue;const args={};p.slots.forEach((slot,i)=>args[slot]=match[i+1]);return leading+(language==='zh'?p.key:messages[p.key][language]||p.key).replace(/\{(\d+)\}/g,(_,n)=>['选择 {0}','段落 {0}{1}','{0}的快捷键 {1} 已被占用，请在设置中更换或清空','部分快捷键被占用：{0}','正在下载 {0} MB{1}','{0} · 已用时 {1} 秒','{0} Windows OCR 组件 {1}/{2}：{3}{4}'].includes(p.key)&&depth<2?translate(args[n],depth+1):args[n]??'')+trailing;}
  return text;
 }
 const ignored='script,style,code,pre,[data-i18n-ignore],.preset-item strong,#status-engine,.history-item p,option[value^="preset:"]';
 function skip(element){return !element||!!element.closest(ignored)||!!element.closest('textarea')||!!element.closest('#output:not(.empty)');}
 function updateText(node){if(skip(node.parentElement))return;const current=node.nodeValue,old=textBindings.get(node);const source=old&&current===old.rendered?old.source:current;const context=node.parentElement.dataset.i18nKey;const rendered=context&&messages[context]?(language==='zh'?source:messages[context][language]||source):translate(source);textBindings.set(node,{source,rendered});if(current!==rendered)node.nodeValue=rendered;}
 function updateAttributes(element){if(element.closest(ignored))return;let bindings=attributeBindings.get(element);if(!bindings){bindings=new Map();attributeBindings.set(element,bindings)}for(const key of attributes){if(!element.hasAttribute(key))continue;if(key==='title'&&element.id==='engine'&&element.value.startsWith('preset:')&&document.body.dataset.resultMode!=='ocr_only')continue;const current=element.getAttribute(key),old=bindings.get(key),source=old&&current===old.rendered?old.source:current,rendered=translate(source);bindings.set(key,{source,rendered});if(current!==rendered)element.setAttribute(key,rendered);}}
 function apply(root=document.documentElement){if(root.nodeType===Node.TEXT_NODE){updateText(root);return;}if(root.nodeType!==Node.ELEMENT_NODE&&root.nodeType!==Node.DOCUMENT_NODE&&root.nodeType!==Node.DOCUMENT_FRAGMENT_NODE)return;const element=root.nodeType===Node.ELEMENT_NODE?root:null;if(element){if(element.closest(ignored))return;updateAttributes(element);if(skip(element))return;}for(const child of [...root.childNodes])apply(child);}
 function enqueue(node){dirty.add(node);if(scheduled)return;scheduled=true;queueMicrotask(()=>{scheduled=false;const nodes=[...dirty];dirty.clear();const roots=new Set(nodes);for(const node of nodes){if(!node.isConnected)continue;let parent=node.parentNode;while(parent&&!roots.has(parent))parent=parent.parentNode;if(!parent)apply(node);}});}
 function setLanguage(value){const next=normalize(value);if(initialized&&next===language)return;initialized=true;revision++;language=next;document.documentElement.lang=locales[language];try{localStorage.setItem('paperbridge-interface-language',language)}catch{}apply();window.dispatchEvent(new CustomEvent('paperbridge-language-changed',{detail:{language}}));}
 const confirmDialog=window.confirm.bind(window);window.confirm=message=>confirmDialog(translate(message));
 window.PaperBridgeI18n={t:translate,apply,setLanguage,normalize,get language(){return language}};
 try{language=normalize(localStorage.getItem('paperbridge-interface-language'))}catch{}
 new MutationObserver(records=>{for(const record of records){if(record.type==='childList'){for(const node of record.addedNodes)enqueue(node);}else enqueue(record.target);}}).observe(document.documentElement,{subtree:true,childList:true,characterData:true,attributes:true,attributeFilter:[...attributes,'class']});
 setLanguage(language);
 async function refresh(){const ticket=revision;try{const c=await window.PaperBridgeSettings.read();if(ticket===revision)setLanguage(c.interface_language||'zh')}catch{}}
 window.__TAURI__?.event?.listen('interface-language-changed',e=>setLanguage(e.payload.language));
 window.addEventListener('focus',refresh);window.PaperBridgeI18n.ready=refresh();
})();
