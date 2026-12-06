(function(){
 const invoke=window.__TAURI__.core.invoke;let presets=[],settingsReady=false,platform={},resultMode=null;
 const base=[['在线',[['google','Google'],['mymemory','MyMemory'],['lingva','Lingva'],['libretranslate','LibreTranslate']]],['离线',[['hymt','HY-MT1.5'],['hymt3','HY-MT3'],['argos','Argos']]]];
 const locals=new Map([
  ['hymt',{name:'HY-MT1.5',category:'translation',runtimeKey:'hymt',options:'hymt',preloadControl:'hymt-preload',configurable:true}],
  ['hymt3',{name:'HY-MT3',category:'translation',runtimeKey:'hymt3',options:'hymt',preloadControl:'hymt3-preload',configurable:true}],
  ['argos',{name:'Argos',category:'translation',runtimeKey:'argos',preloadControl:'hymt-preload'}],
  ['RapidOCR',{name:'RapidOCR',category:'ocr',runtimeKey:'ocr'}],
  ['EasyOCR',{name:'EasyOCR',category:'ocr',runtimeKey:'easyocr'}],
  ['Tesseract',{name:'Tesseract',category:'ocr',runtimeKey:'tesseract',libraryFlag:'tesseract_resident'}],
  ['PaddleOCR-VL-1.8',{name:'PaddleOCR-VL-1.8',category:'ocr',runtimeKey:'paddleocr',options:'paddle',configurable:true}],
  ['Windows',{name:'Windows OCR',category:'ocr',runtimeKey:'windowsocr',system:true}]
 ]);
 function local(id,settings){const definition=locals.get(id);if(!definition)return null;const flags=settings?.platform||platform,resident=!definition.libraryFlag||flags[definition.libraryFlag]===true;return{...definition,id,resident,runtimeKey:resident?definition.runtimeKey:null};}
 function registerLocal(id,definition){if(!definition?.name||!['translation','ocr'].includes(definition.category)||!definition.runtimeKey||(definition.configurable&&!definition.options))throw new Error('Incomplete local model definition');locals.set(id,{...definition});if(definition.category==='translation'){const entries=base[1][1],at=entries.findIndex(([key])=>key===id);if(at<0)entries.push([id,definition.name]);else entries[at]=[id,definition.name];}}
 function fill(select,groups){if(!select)return;const value=select.value;select.replaceChildren();for(const[label,entries]of groups){const group=document.createElement('optgroup');group.label=label;for(const[id,name]of entries)group.append(new Option(name,id));if(group.children.length)select.append(group)}select.value=value;if(!select.value&&select.options.length){select.value=['ocr-engine','result-ocr-engine'].includes(select.id)?'RapidOCR':'hymt';if(!select.value)select.selectedIndex=0;}}
 function ocrGroups(){return [['本地',[...locals].filter(([,d])=>d.category==='ocr'&&!d.system).map(([id,d])=>[id,d.name])],['系统',platform.windows_ocr===false?[]:[...locals].filter(([,d])=>d.category==='ocr'&&d.system).map(([id,d])=>[id,d.name])],['API 预设',presets.filter(p=>['openai','openai-compatible','gemini','anthropic'].includes(p.provider)&&(p.profile?.vision===true||p.profile?.direct===true)).map(p=>['preset:'+p.id,p.name])]];}

 function result(mode,selected){resultMode=mode;const select=document.getElementById('engine');if(!select)return;const value=selected??select.value;fill(select,mode==='ocr_only'?ocrGroups():[...base,['API 预设',presets.map(p=>['preset:'+p.id,p.name])]]);if(value){select.value=value;if(!select.value&&!settingsReady){select.append(new Option(value,value));select.value=value;}if(!select.value&&select.options.length)select.selectedIndex=0;}select.setAttribute('aria-label',mode==='ocr_only'?'文字识别引擎':'翻译引擎');select.title=mode==='ocr_only'?'切换 OCR 引擎，重新识别当前截图；仅用于此小窗':select.selectedOptions[0]?.textContent||'翻译引擎';}
 async function refresh(settings){const c=settings||await window.PaperBridgeSettings.read();presets=c.api_presets||[];platform=c.platform||{};settingsReady=true;const api=presets.map(p=>['preset:'+p.id,p.name]);for(const id of ['provider-select','doc-engine'])fill(document.getElementById(id),[...base,['API 预设',api]]);if(resultMode!==null)result(resultMode);else fill(document.getElementById('engine'),[...base,['API 预设',api]]);fill(document.getElementById('ocr-engine'),ocrGroups());fill(document.getElementById('result-ocr-engine'),ocrGroups());return c;}

 window.PaperBridgeEngines={refresh,result,local,registerLocal,name(id){return presets.find(p=>'preset:'+p.id===id)?.name||id;},ready:null};
 window.PaperBridgeEngines.ready=refresh().catch(()=>{});
 window.__TAURI__.event?.listen('api-presets-changed',async e=>{const c=await refresh();if(e.payload.selected){const select=document.getElementById('provider-select');if(select){select.value=e.payload.selected;select.dispatchEvent(new Event('change'));}}window.dispatchEvent(new CustomEvent('engine-presets-updated',{detail:c}));});
})();
