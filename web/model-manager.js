(function(){
 const root=document.getElementById('model-manager');if(!root)return;
 const invoke=window.__TAURI__.core.invoke,names=Object.fromEntries((window.PAPERBRIDGE_LANGUAGES||[]).map(l=>[l.code,l.name]));
 const tr=text=>window.PaperBridgeI18n?.t(text)||text;
 Object.assign(names,{zt:'中文（繁体）',pb:'葡萄牙语（巴西）',eo:'世界语',sv:'瑞典语',tl:'菲律宾语'});
 const services={openai:'OpenAI','openai-compatible':'自定义 API',gemini:'Gemini',anthropic:'Claude',deepl:'DeepL API',libretranslate:'LibreTranslate',lingva:'Lingva'};
 const urls={openai:'https://api.openai.com/v1',gemini:'https://generativelanguage.googleapis.com/v1beta',anthropic:'https://api.anthropic.com/v1',deepl:'https://api-free.deepl.com/v2',libretranslate:'https://translate.disroot.org',lingva:'https://lingva.vercel.app','openai-compatible':''};
 const tess={en:'eng',zh:'chi_sim',zht:'chi_tra',ja:'jpn',ko:'kor',de:'deu',fr:'fra',ru:'rus',es:'spa',it:'ita',pt:'por',ar:'ara'};
 let category='ocr',engine='rapidocr',filter='all',service='openai',inventory={},argos=[],easyCodes=[],rows=[],busy=false,apiBusy=false,job={active:false},jobRevision=0,loaded=false,requestVersion=0,pendingScroll=null,pendingView=null,inventoryTime=0,inventoryRequest=null,pendingTool='',installQueueRunning=false;
 root.innerHTML=`<div class="manager-top"><div class="manager-categories"><button data-category="ocr">OCR</button><button data-category="translation" data-i18n-key="翻译分类标签">翻译</button><button data-category="api">API</button></div><div class="manager-top-actions"><button data-act="detach" class="plain-action" title="在新窗口中打开模型管理" aria-label="在新窗口中打开模型管理"><span>在新窗口打开</span><svg class="new-window-icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M14 3h7v7m0-7-9 9M10 5H4v15h15v-6"/><path d="M4 8h6"/></svg></button><button data-act="refresh" class="refresh-button manager-refresh" title="刷新模型状态" aria-label="刷新模型状态">${window.PaperBridgeIcons.refresh}</button></div></div><div class="manager-engine-row"><div class="manager-engines"></div><div class="manager-engine-actions"></div></div><div class="manager-toolbar"><div class="manager-filters"></div><input class="manager-search" type="search" placeholder="搜索语言、模型或代码" aria-label="搜索模型"></div><div class="manager-table-wrap"><table class="manager-table"><thead><tr><th class="select-col"><input data-act="select-all" type="checkbox" aria-label="选择当前列表"></th><th>语言／组件</th><th>语言包／模型</th><th>状态</th></tr></thead><tbody></tbody></table></div><div class="manager-api" hidden></div><div class="manager-bottom"><div class="manager-progress-block"><div class="manager-task-heading"><span class="manager-task-name" hidden></span><span class="manager-download-threads" hidden></span></div><span class="manager-message" role="status"></span><progress class="manager-progress" aria-label="模型下载进度" hidden></progress></div><button data-act="install" class="secondary" title="立即安装所选组件，无需点击保存设置">安装所选项</button><button data-act="remove" class="secondary danger-text" title="从磁盘删除所选的模型文件">删除所选文件</button></div>`;
 const q=s=>root.querySelector(s),qa=s=>[...root.querySelectorAll(s)],standalone=Boolean(document.body.dataset.modelsStandalone);
 const statusHeading=q('thead th:last-child');statusHeading.innerHTML='<div class="manager-status-filter-row"><span>状态</span><select class="manager-status-filter" aria-label="筛选模型状态"><option value="all">全部</option><option value="installed">已安装</option><option value="available">未安装</option></select></div>';
 const statusFilter=q('.manager-status-filter');statusFilter.title='筛选模型状态';languagePicker(statusFilter,{flags:false,popupWidth:144,align:'end'});const statusButton=statusFilter.parentElement.querySelector('.language-trigger');statusButton.insertAdjacentHTML('beforeend',window.PaperBridgeIcons.filter);statusFilter.onchange=()=>{filter=statusFilter.value;renderTable()};
 const transfers=document.createElement('div');transfers.className='manager-transfer-controls';transfers.hidden=true;transfers.innerHTML='<button data-transfer="pause" class="plain-action" title="暂停后台安装，保留已下载内容">暂停</button><button data-transfer="cancel" class="plain-action danger-text" title="取消本次安装，保留已下载内容供下次续传">取消安装</button>';q('.manager-progress-block').after(transfers);
 function installBusyNotice(){window.notifyUser?.(tr('已有下载或安装任务正在进行'),{level:'info',key:'model-install-busy',detail:tr('请等待当前任务完成，或取消当前任务后再安装其他项目。')});}
 function renderInstallButton(){const blocked=Boolean(job.active||busy||installQueueRunning),available=rows.some(r=>!r.readonly&&!r.pending&&r.available!==false),button=q('[data-act=install]');button.disabled=!blocked&&!available;button.setAttribute('aria-disabled',String(blocked||!available));}
 function renderJob(){
  const taskName=q('.manager-task-name'),target=job.target||job.progress?.file||({'hymt_gpu_install':'GPU 推理引擎','hymt_cpu_install':'CPU 推理引擎','tesseract_install':'Tesseract 引擎','easyocr_install':'EasyOCR CPU 引擎'}[job.label])||'';
  taskName.textContent=target;taskName.hidden=!target;taskName.title=job.progress?.file||target;
  const progress=job.progress||{},threadLabel=q('.manager-download-threads'),count=Number(progress.threads),hasCount=Number.isInteger(count)&&count>0,limit=Number(job.configured_threads)||(hasCount?count:0),format=(text,...values)=>(window.PaperBridgeI18n?.t(text)||text).replace(/\{(\d+)\}/g,(_,index)=>values[Number(index)]??'');
  threadLabel.hidden=!job.active||progress.phase!=='download'||!Number.isInteger(limit)||limit<1;
  if(!threadLabel.hidden){threadLabel.textContent=hasCount?format('下载线程：{0} / {1}',count,limit):format('下载线程上限：{0}',limit);if(progress.transport==='pip')threadLabel.textContent+=' · '+format('依赖下载');threadLabel.title=hasCount?format('实际下载线程：{0}，本次任务上限：{1}。',count,limit):format('本次任务的下载线程上限为 {0}；不支持分段的下载源使用单线程。',limit);if(progress.transport==='pip')threadLabel.title+=' '+format('引擎依赖由 pip 单连接下载；模型文件支持分段时使用设置的线程上限。');}

  transfers.hidden=!job.active;
  const pause=transfers.querySelector('[data-transfer=pause]'),cancel=transfers.querySelector('[data-transfer=cancel]'),paused=['paused','pausing'].includes(job.status);
  pause.textContent=paused?'继续':'暂停';pause.dataset.action=paused?'resume':'pause';pause.disabled=job.pausable===false||['pausing','cancelling','resuming'].includes(job.status);cancel.disabled=job.cancellable===false||job.status==='cancelling';for(const [b,waiting] of [[pause,['pausing','resuming'].includes(job.status)],[cancel,job.status==='cancelling']]){if(waiting)b.setAttribute('aria-busy','true');else b.removeAttribute('aria-busy');}
  qa('[data-tool]').forEach(b=>b.disabled=Boolean(job.active||busy));renderInstallButton();q('[data-act=remove]').disabled=Boolean(job.active||busy)||!rows.some(r=>r.installed&&!r.readonly&&!r.pending&&r.removable!==false);
  if(job.active){const p=job.progress||{},bar=q('.manager-progress');bar.hidden=false;if(Number(p.total)>0){bar.max=p.total;bar.value=Math.min(p.downloaded||0,p.total)}else bar.removeAttribute('value');const progressMessage=['hymt_gpu_install','hymt3_gpu_install'].includes(job.label)&&p.message==='正在启用 CPU 推理引擎'?'正在启用 GPU 推理引擎':p.message;message(job.status==='pausing'?'正在暂停…':job.status==='cancelling'?'正在取消安装…':job.status==='paused'?'已暂停，下载进度已保留':(p.phase==='download'&&Number.isFinite(Number(p.downloaded))?(p.file?p.file+' · ':'')+(Number(p.total)>0?format('正在下载 {0} MB / {1} MB',(Number(p.downloaded)/1048576).toFixed(1),(Number(p.total)/1048576).toFixed(1)):format('正在下载 {0} MB',(Number(p.downloaded)/1048576).toFixed(1))):progressMessage||format('正在下载 {0} MB',((p.downloaded||0)/1048576).toFixed(1))));}
 }
 async function syncJob(){const revision=jobRevision;try{const state=await invoke('install_job_state');if(revision===jobRevision&&state&&typeof state.active==='boolean'){job=state;renderJob();}}catch{}}
 transfers.querySelectorAll('button').forEach(b=>b.onclick=async()=>{try{job=await invoke('install_job_control',{id:job.id,action:b.dataset.transfer==='cancel'?'cancel':b.dataset.action});renderJob()}catch(e){notify('无法控制安装任务',true,String(e))}});
 window.__TAURI__.event?.listen('install-job-state',e=>{const wasActive=job.active;jobRevision++;job=e.payload;renderJob();if(wasActive&&!job.active&&!busy){q('.manager-progress').hidden=true;activate(true).then(()=>message(job.message||''));}});
 const enginePanel=document.createElement('div');enginePanel.className='manager-engine-panel';enginePanel.hidden=true;q('.manager-engine-row').after(enginePanel);
 if(standalone){
  const controls=document.createElement('div');controls.className='manager-window-controls';
  controls.innerHTML='<button data-window="minimize" title="最小化" aria-label="最小化"><svg viewBox="0 0 24 24"><path d="M5 12h14"/></svg></button><button data-window="maximize" title="最大化／还原" aria-label="最大化／还原"><svg viewBox="0 0 24 24"><rect x="5" y="5" width="14" height="14" rx="1"/></svg></button><button data-window="close" title="关闭模型管理" aria-label="关闭模型管理"><svg viewBox="0 0 24 24"><path d="m6 6 12 12M18 6 6 18"/></svg></button>';
  q('.manager-top-actions').append(controls);
  controls.querySelectorAll('button').forEach(b=>b.onclick=()=>invoke('model_window_action',{action:b.dataset.window,backgroundTask:job.active||installQueueRunning}).catch(e=>notify('窗口操作失败',true,String(e))));
  q('.manager-top').onmousedown=e=>{if(e.button===0&&!e.target.closest('button,input,select,a'))invoke('model_window_action',{action:'drag'}).catch(()=>{})};
  q('.manager-top').ondblclick=e=>{if(!e.target.closest('button,input,select,a'))invoke('model_window_action',{action:'maximize'}).catch(()=>{})};
 }
 function message(text,error=false){q('.manager-message').textContent=text;q('.manager-message').classList.toggle('error',error)}
 function notify(text,error=false,detail=''){window.notifyUser?.(text,{level:error?'error':'success',detail})}
 function lang(code){const span=document.createElement('span');span.className='manager-language';flagContent(span,{value:code,textContent:names[code]||code});return span}
 function categoryEngines(){return category==='translation'?[['hymt','HY-MT1.5'],['hymt3','HY-MT3'],['argos','Argos']]:[['rapidocr','RapidOCR'],['tesseract','Tesseract'],['easyocr','EasyOCR'],['paddleocr','PaddleOCR-VL-1.8'],...(inventory.platform==='windows'?[['windows','Windows']]:[])]}
 function buildRows(){
  if(category==='translation'){
   if(engine==='argos')return [{id:'engine',kind:'engine',label:'Argos 翻译引擎',code:'CTranslate2 · CPU',installed:inventory.rapidocr,readonly:true},...argos.map(p=>({id:p.source_code+'-'+p.target_code,from:p.source_code,to:p.target_code,code:p.source_code+' → '+p.target_code,installed:p.installed,available:p.available,pair:[p.source_code,p.target_code]}))];
   const info=inventory[engine+'_info']||{},models=info.models||(engine==='hymt'?[{id:'1.8b-q4_k_m',name:'HY-MT1.5-1.8B · Q4_K_M',installed:inventory.hymt_model}]:[]);
   return [{id:'cpu_runtime',kind:'engine',label:'CPU 推理引擎',code:'llama.cpp · CPU',installed:info.cpu_installed??inventory.hymt_runtime,installAction:engine+'_cpu_install'},
    {id:'gpu_runtime',kind:'engine',label:'GPU 推理引擎',code:'llama.cpp · Vulkan',installed:info.gpu_installed||false,installAction:engine+'_gpu_install'},
    ...models.map(m=>({id:m.id,label:m.name,code:'GGUF · '+(m.size?(m.size/1073741824).toFixed(2)+' GiB':'Q4_K_M'),installed:m.installed,available:m.available,incompatible:m.available===false,title:m.available===false?'当前推理引擎暂不支持此模型架构，请等待后续引擎适配':'',installAction:engine+'_model_install'})),
    ...(engine==='hymt3'?['1.8B','7B','30B-A3B']:[]).map(size=>({id:'unsupported-mt3-'+size+'-FP8',label:'Hy-MT3-'+size+'-FP8',code:'Transformers · Safetensors',installed:false,available:false,incompatible:true,title:'此格式需要其他运行后端，当前仅支持 GGUF；不会下载无法使用的模型'})),
    ...(engine==='hymt'?['1.8B','7B']:[]).flatMap(size=>['FP8','GPTQ-Int4'].map(quant=>({id:'unsupported-'+size+'-'+quant,label:'HY-MT1.5-'+size+'-'+quant,code:'Transformers · Safetensors',installed:false,available:false,incompatible:true,title:'此格式需要其他运行后端，当前仅支持 GGUF；不会下载无法使用的模型'})))];
  }
  if(engine==='paddleocr'){const info=inventory.paddleocr_info||{},models=info.models||[{id:'bf16',name:'PaddleOCR-VL-1.8 · BF16',format:'Safetensors',size:1928663007,installed:inventory.paddleocr_model}];return [
   {id:'gguf_cpu',kind:'engine',label:'CPU 推理引擎 · GGUF',code:'llama.cpp · CPU',installed:info.gguf_cpu_installed,installAction:'paddleocr_gguf_cpu_install',removable:false},
   {id:'gguf_gpu',kind:'engine',label:'GPU 推理引擎 · GGUF',code:'llama.cpp · Vulkan',installed:info.gguf_gpu_installed,installAction:'paddleocr_gguf_gpu_install',removable:false},
   {id:'cpu',kind:'engine',label:'CPU 推理引擎 · Safetensors',code:'Transformers · PyTorch CPU',installed:inventory.paddleocr_cpu,installAction:'paddleocr_cpu_install',removable:false},
   {id:'cuda',kind:'engine',label:'GPU 推理引擎 · Safetensors',code:'Transformers · PyTorch CUDA 12.8',installed:inventory.paddleocr_cuda,installAction:'paddleocr_cuda_install',removable:false},
   ...models.map(m=>({id:m.id,label:m.name+' · '+m.format,code:m.format+' · '+(m.size/1073741824).toFixed(2)+' GiB',installed:m.installed,available:m.available,installAction:'paddleocr_model_install'}))];}
  if(engine==='rapidocr')return [{id:'engine',kind:'engine',label:'RapidOCR 引擎',code:'ONNX Runtime · CPU',installed:inventory.rapidocr,readonly:true},{id:'det',label:'文字检测',code:'RapidOCR · ONNX',installed:inventory.rapidocr,readonly:true},{id:'rec',label:'中文／英语识别',languages:['zh','en'],code:'RapidOCR · ONNX',installed:inventory.rapidocr,readonly:true},{id:'cls',label:'方向分类',code:'RapidOCR · ONNX',installed:inventory.rapidocr,readonly:true}];
  if(engine==='windows')return [{id:'engine',kind:'engine',label:'Windows OCR 引擎',code:'Windows Runtime',installed:true,readonly:true},...Object.keys(tess).map(code=>({id:code,from:code,pending:(inventory.windows_pending||[]).includes(code),code:{en:'en-US',zh:'zh-CN',zht:'zh-TW',ja:'ja-JP',ko:'ko-KR',de:'de-DE',fr:'fr-FR',ru:'ru-RU',es:'es-ES',it:'it-IT',pt:'pt-BR',ar:'ar-SA'}[code],installed:(inventory.windows_languages||[]).some(l=>code==='zht'?/zh-(Hant|TW|HK)/i.test(l):code==='zh'?/zh-(Hans|CN)/i.test(l):l.toLowerCase().startsWith(code+'-'))}))];
  const engineRow={id:'engine',kind:'engine',label:engine==='tesseract'?'Tesseract 引擎':'EasyOCR CPU 引擎',code:engine==='tesseract'?'Tesseract':'EasyOCR · PyTorch CPU',installed:Boolean(inventory[engine]),installAction:engine==='tesseract'?'tesseract_install':'easyocr_install',removable:false,title:inventory[engine==='tesseract'?'tesseract':'easyocr_program']||''};
  const codes=engine==='tesseract'?Object.keys(tess):easyCodes;
  return [engineRow,...codes.map(code=>({id:code,from:code,code:engine==='tesseract'?tess[code]:code,installed:engine==='tesseract'?(inventory.tesseract_languages||[]).includes(tess[code]):(inventory.easyocr_languages||[]).includes(code),installAction:engine==='tesseract'?'tesseract_language':'easyocr_language'}))];
 }
 function visibleRows(){const search=q('.manager-search').value.trim().toLowerCase();return rows.filter(r=>(filter==='all'||(filter==='installed'?r.installed:!r.installed))&&(!search||[r.label,r.code,names[r.from],names[r.to],... [r.label,r.code,names[r.from],names[r.to]].map(v=>window.PaperBridgeI18n?.t(v||'')||v)].join(' ').toLowerCase().includes(search)))}
 function renderTable(){
  statusFilter.value=filter;statusFilter.closest('.manager-status-filter-row').dataset.filtered=String(filter!=='all');
  const body=q('tbody');body.replaceChildren();const visible=visibleRows();
  for(const r of visible){const tr=document.createElement('tr');tr.dataset.id=r.id;tr.dataset.kind=r.kind||'model';if(r.title)tr.title=r.title;const select=document.createElement('td'),check=document.createElement('input');check.type='checkbox';check.setAttribute('aria-label','选择 '+(r.label||names[r.from]||r.code));check.disabled=r.readonly||r.pending||(!r.installed&&r.available===false);select.append(check);const label=document.createElement('td');if(r.languages){const group=document.createElement('span');group.className='manager-language-group';group.append(...r.languages.map(lang));label.append(group);}else if(r.from){label.append(lang(r.from));if(r.to){const arrow=document.createElement('span');arrow.className='manager-direction';arrow.textContent='→';label.append(arrow,lang(r.to))}}else label.textContent=r.label;const code=document.createElement('td');code.textContent=r.code;const state=document.createElement('td'),chip=document.createElement('span');chip.className='model-status '+(r.installed?'installed':'missing');if(r.incompatible)chip.classList.add('incompatible');chip.textContent=r.incompatible?'暂不兼容':r.pending?'待重启':r.installed?'已安装':r.available===false?'不可用':'未安装';if(r.readonly&&engine==='rapidocr')chip.title='随程序提供';state.append(chip);tr.append(select,label,code,state);body.append(tr)}
  if(!visible.length){const tr=document.createElement('tr'),td=document.createElement('td');td.colSpan=4;td.className='manager-empty';td.textContent=engine==='easyocr'&&!inventory.easyocr?'请先安装 EasyOCR CPU 引擎，再选择语言模型':'没有匹配的项目';tr.append(td);body.append(tr)}
  const counts={all:rows.length,installed:rows.filter(r=>r.installed).length,available:rows.filter(r=>!r.installed).length};q('.manager-filters').replaceChildren(...[['all','全部'],['installed','已安装'],['available','未安装']].map(([id,label])=>{const b=document.createElement('button');b.type='button';b.className=id===filter?'active':'';b.textContent=label+' '+counts[id];b.onclick=()=>{filter=id;renderTable()};return b}));
  q('[data-act=select-all]').checked=false;
  q('[data-act=install]').textContent='安装所选项';q('[data-act=remove]').textContent='删除所选文件';
  q('[data-act=install]').hidden=q('[data-act=remove]').hidden=engine==='rapidocr'&&category==='ocr';
  renderInstallButton();q('[data-act=remove]').disabled=(busy||job.active)||!rows.some(r=>r.installed&&!r.readonly&&!r.pending&&r.removable!==false);q('[data-act=select-all]').disabled=busy||!visible.some(r=>!r.readonly&&!r.pending&&r.available!==false);
  if(pendingScroll!==null){q('.manager-table-wrap').scrollTop=pendingScroll;pendingScroll=null;}
 }
 function render(){
  root.dataset.category=category;
  qa('[data-category]').forEach(b=>{b.classList.toggle('active',b.dataset.category===category);});
  const api=category==='api';if(q('.manager-paddle-options'))q('.manager-paddle-options').hidden=api||engine!=='paddleocr';if(q('.manager-hymt-options'))q('.manager-hymt-options').hidden=api||!['hymt','hymt3'].includes(engine);q('.manager-api').hidden=!api;for(const selector of ['.manager-toolbar','.manager-table-wrap','[data-act=install]','[data-act=remove]'])q(selector).hidden=api;
  q('.manager-engines').hidden=api;q('.manager-engine-actions').hidden=api;enginePanel.hidden=api||category!=='ocr'||!['tesseract','easyocr'].includes(engine);if(api){if(!inventoryTime){q('.manager-api').textContent='正在读取预设…';return;}renderApi();return}
  q('.manager-engines').replaceChildren(...categoryEngines().map(([id,label])=>{const b=document.createElement('button');b.textContent=label;b.className=engine===id?'active':'';b.onclick=()=>{engine=id;filter='all';q('.manager-search').value='';activate()};return b}));
  const actions=q('.manager-engine-actions');actions.replaceChildren();
  const add=(parent,text,action,title)=>{const b=document.createElement('button');b.className='plain-action';b.textContent=text;b.title=title||text;b.disabled=busy||job.active;b.dataset.tool=action;if(pendingTool===action)b.setAttribute('aria-busy','true');b.onclick=async()=>{pendingTool=action;try{await task(async()=>{await Promise.all([window.PaperBridgeLocalModelOptions?.settled(),window.PaperBridgeHymtOptions?.settled()]);const result=await invoke('model_tool',{action});const text=action==='tesseract_install'?'Tesseract 引擎已安装':action==='tesseract_check'?(result.version||'Tesseract 引擎可用'):action==='easyocr_install'?'EasyOCR CPU 引擎已就绪':action==='easyocr_check'?'EasyOCR '+(result.version||'')+' 引擎可用':action==='easyocr_path'?'已选用现有 EasyOCR 环境':action==='tesseract_path'?'已选用现有 Tesseract 程序':action==='paddleocr_check'?'PaddleOCR-VL '+(result.version||'')+' 引擎可用':action==='paddleocr_path'?'已选用现有 PaddleOCR-VL 环境':'';if(text){notify(text);return{message:text};}});}finally{pendingTool='';qa('[data-tool]').forEach(b=>b.removeAttribute('aria-busy'));}};parent.append(b)};
  enginePanel.replaceChildren();enginePanel.hidden=true;
  if(category==='ocr'&&['tesseract','easyocr'].includes(engine)){
   const ready=Boolean(inventory[engine]);
   if(ready)add(actions,'检查引擎',engine==='tesseract'?'tesseract_check':'easyocr_check');
   add(actions,'选择已有程序',engine==='tesseract'?'tesseract_path':'easyocr_path',engine==='tesseract'?'指定电脑上已安装的 tesseract.exe；此操作不会下载引擎或语言模型':'选择已安装 EasyOCR 的 Python 环境中的 python.exe；先校验环境，语言模型仍在本程序目录管理');
  }
  const options=q('.manager-hymt-options')||(()=>{const e=document.createElement('div');e.className='manager-hymt-options';q('.manager-toolbar').before(e);return e})();
  options.hidden=category!=='translation'||!['hymt','hymt3'].includes(engine);
  if(!options.hidden&&inventory[engine+'_info'])window.PaperBridgeHymtOptions.mount(options,inventory[engine+'_info'],engine);
  if(engine==='paddleocr'){
   add(actions,'检查引擎','paddleocr_check','检查当前所选模型和运行设备对应的引擎，不加载模型或下载文件');
   if(!(inventory.paddleocr_info?.selected_model||'bf16').startsWith('gguf-'))add(actions,'选择已有程序','paddleocr_path','选择已安装 PaddleOCR-VL 的 Python 环境中的 python.exe；先校验环境，模型仍在本程序目录管理');

  }
  const paddleOptions=q('.manager-paddle-options')||(()=>{const e=document.createElement('div');e.className='manager-paddle-options';q('.manager-toolbar').before(e);return e})();paddleOptions.hidden=category!=='ocr'||engine!=='paddleocr';if(!paddleOptions.hidden&&inventory.paddleocr_info)window.PaperBridgePaddleOptions.mount(paddleOptions,inventory.paddleocr_info);
  if(engine==='windows')add(actions,'Windows 语言设置','windows_settings');
  rows=buildRows();renderTable();
 }
 let presetId='',presetDraft=null;
 function blankPreset(){const names=new Set((inventory.api_presets||[]).map(p=>p.name));let n=1;while(names.has(tr('API 预设 {0}').replace('{0}',n)))n++;return{id:'',name:tr('API 预设 {0}').replace('{0}',n),provider:service,profile:{url:urls[service]||'',model:'',vision:false,direct:false},key:''};}
 function usePreset(id){presetId=id;presetDraft=null;renderApi()}
 function renderApi(){
  const el=q('.manager-api'),presets=inventory.api_presets||[];
  if(!presetDraft){const saved=presets.find(p=>p.id===presetId)||presets[0];presetDraft=saved?{...structuredClone(saved),key:''}:blankPreset();presetId=presetDraft.id;}
  el.innerHTML='<div class="preset-workspace"><aside class="preset-sidebar"><div class="preset-heading"><strong>API 预设</strong><button class="plain-action" data-preset="add" title="新增预设">新增</button><button class="plain-action" data-preset="copy" data-i18n-key="复制预设标签" title="复制已保存的预设">复制</button></div><div class="preset-list"></div></aside><section class="preset-editor"><div class="preset-heading"><strong>编辑预设</strong><div class="preset-actions"><button data-preset="delete" class="plain-action danger-text">删除</button><button data-preset="save" class="secondary">保存</button><button data-preset="use" class="primary">保存并选用</button></div></div><div class="preset-fields"><label>预设名称<input name="preset-name" maxlength="60" autocomplete="off"></label><label>服务类型<select name="service"></select></label><label class="preset-wide">API 地址<input name="url" type="url" autocomplete="off"></label><label class="api-model">模型名称<input name="model" autocomplete="off"></label><label class="api-mode">模式<select name="mode"><option value="text">仅翻译文本</option><option value="vision">文字与图片识别</option><option value="direct">截图直接翻译</option></select></label><label class="preset-wide preset-key">API 密钥<input name="key" type="password" autocomplete="new-password" placeholder="留空保留已保存的密钥"></label></div><div class="preset-key-row"><span class="api-key-status"></span><button data-preset="key" class="plain-action danger-text">清除密钥</button></div></section></div>';
  const draft=presetDraft,field=n=>el.querySelector('[name="'+n+'"]'),select=field('service');
  for(const[id,name]of Object.entries(services))select.append(new Option(name,id));select.value=draft.provider;
  field('preset-name').value=draft.name;field('url').value=draft.profile.url||urls[draft.provider]||'';field('url').readOnly=['openai','gemini','anthropic'].includes(draft.provider);field('model').value=draft.profile.model||'';field('key').value=draft.key||'';field('mode').value=draft.profile.direct?'direct':draft.profile.vision?'vision':'text';
  el.querySelector('.api-model').hidden=el.querySelector('.api-mode').hidden=['deepl','libretranslate','lingva'].includes(draft.provider);el.querySelector('.preset-key').hidden=draft.provider==='lingva';
  const saved=presets.find(p=>p.id===draft.id),hasKey=saved?.provider===draft.provider&&saved?.profile.url===draft.profile.url&&saved?.has_key;
  el.querySelector('.api-key-status').textContent=draft.provider==='lingva'?'无需密钥':hasKey?'密钥已保存':'尚未保存密钥';
  async function reorder(source,target,after){if(apiBusy||source===target)return;capture();const ids=presets.map(p=>p.id),at=ids.indexOf(source);if(at<0)return;ids.splice(at,1);const dest=ids.indexOf(target);if(dest<0)return;ids.splice(dest+(after?1:0),0,source);await task(async()=>{const result=await invoke('reorder_api_presets',{ids});inventory.api_presets=result.presets||[];renderApi();notify('API 预设顺序已保存')})}
  for(const [index,p]of presets.entries()){const row=document.createElement('div');row.className='preset-sort-row';row.dataset.presetId=p.id;row.dataset.dragLabel=p.name;const grip=document.createElement('button');grip.type='button';grip.className='sort-grip';grip.title='拖动调整顺序，也可按上下方向键';grip.setAttribute('aria-label','拖动排序');grip.innerHTML=window.PaperBridgeDragSort.grip;grip.disabled=apiBusy;window.PaperBridgeDragSort.bind(grip,{row,selector:'.preset-sort-row',onDrop:(target,after)=>reorder(p.id,target.dataset.presetId,after),onStep:delta=>{const target=presets[index+delta];if(target)reorder(p.id,target.id,delta>0)}});const b=document.createElement('button');b.type='button';b.className='preset-item'+(p.id===presetId?' active':'');const title=document.createElement('strong'),type=document.createElement('span');title.textContent=p.name;type.textContent=services[p.provider]||p.provider;b.append(title,type);b.onclick=()=>usePreset(p.id);row.append(grip,b);el.querySelector('.preset-list').append(row);}
  if(!presets.length){const empty=document.createElement('p');empty.className='preset-empty';empty.textContent='尚未保存预设';el.querySelector('.preset-list').append(empty);}
  const capture=()=>{draft.name=field('preset-name').value;draft.profile={url:field('url').value.trim(),model:field('model').value.trim(),vision:field('mode').value!=='text',direct:field('mode').value==='direct'};draft.key=field('key').value;};
  for(const input of el.querySelectorAll('input,select'))input.oninput=capture;
  select.onchange=()=>{capture();draft.provider=select.value;draft.profile={url:urls[draft.provider]||'',model:'',vision:false,direct:false};draft.key='';renderApi()};
  el.querySelector('[data-preset=add]').onclick=()=>{presetId='';presetDraft=blankPreset();renderApi();field('preset-name').focus()};
  for(const action of ['copy','delete','key'])el.querySelector('[data-preset='+action+']').disabled=!draft.id||(action==='key'&&!hasKey)||apiBusy;
  for(const action of ['save','use'])el.querySelector('[data-preset='+action+']').disabled=apiBusy;
  const update=result=>{inventory.api_presets=result.presets||[];presetId=result.id||presetId;presetDraft=null;renderApi()};
  el.querySelector('[data-preset=copy]').onclick=()=>task(async()=>{update(await invoke('copy_api_preset',{id:draft.id}));notify('API 预设已复制')});
  for(const action of ['save','use'])el.querySelector('[data-preset='+action+']').onclick=()=>task(async()=>{capture();const result=await invoke('save_api_preset',{preset:{id:draft.id,name:draft.name,provider:draft.provider,profile:draft.profile},key:draft.key,select:action==='use'});update(result);notify(action==='use'?'API 预设已保存并选用':'API 预设已保存')});
  el.querySelector('[data-preset=delete]').onclick=async()=>{if(!await window.PaperBridgeConfirm.ask('删除此 API 预设？正在使用它的翻译或识别选项会恢复为本地引擎。'))return;task(async()=>{update(await invoke('remove_api_preset',{id:draft.id,keyOnly:false}));notify('API 预设已删除')})};
  el.querySelector('[data-preset=key]').onclick=async()=>{if(!await window.PaperBridgeConfirm.ask('清除此预设保存的 API 密钥？'))return;task(async()=>{update(await invoke('remove_api_preset',{id:draft.id,keyOnly:true}));notify('此预设的密钥已清除')})};
 }
 async function activate(refresh=false){
  const version=++requestVersion,chosenCategory=category,chosenEngine=engine;render();if(job.active)renderJob();else message('正在读取…');
  try{
   if(refresh||!loaded||Date.now()-inventoryTime>3000){
    if(!inventoryRequest)inventoryRequest=invoke('model_inventory').then(value=>{inventory=value;inventoryTime=Date.now();return value}).finally(()=>inventoryRequest=null);
    await inventoryRequest;
   }
   if(version!==requestVersion)return;
   if(chosenCategory==='translation'&&chosenEngine==='argos'){const result=await invoke('models',{action:'catalog',pair:null,refresh});if(version!==requestVersion)return;argos=result.packages||[];}
   if(chosenEngine==='easyocr'&&!easyCodes.length){const result=await invoke('model_tool',{action:'easyocr_catalog'});if(version!==requestVersion)return;easyCodes=result.languages||[];}
   if(version!==requestVersion)return;loaded=true;render();if(job.active)renderJob();else message('');return true;
  }catch(e){if(version!==requestVersion)return;message(String(e),true);notify('读取模型状态失败',true,String(e));return false;}
 }
 async function task(work,api=category==='api'){if(api?apiBusy:(busy||job.active)){if(!api)installBusyNotice();return;}const clicked=api&&root.contains(document.activeElement)?document.activeElement:null;clicked?.setAttribute('aria-busy','true');let failure='',complete='操作完成',cancelled=false,rejectedBusy=false;if(api)apiBusy=true;else busy=true;if(api)qa('.manager-api button').forEach(b=>b.disabled=true);else{render();q('.manager-progress').hidden=false;q('.manager-progress').removeAttribute('value')}if(!job.active)message('正在处理…');try{const result=await work();if(result?.message)complete=result.message}catch(e){failure=String(e);cancelled=failure.startsWith('安装已取消');rejectedBusy=['另一个模型任务正在运行','另一个安装任务正在运行'].includes(failure);if(cancelled)window.notifyUser?.('已取消安装，下载进度已保留');else if(rejectedBusy)installBusyNotice();else notify('模型操作失败',true,failure)}finally{clicked?.removeAttribute('aria-busy');if(api)apiBusy=false;else busy=false;q('.manager-progress').hidden=!job.active;const refreshed=await activate(true);if(job.active)renderJob();else if(refreshed!==false)message(failure||complete,Boolean(failure&&!cancelled&&!rejectedBusy))}}
 async function selectedAction(removing){
  if(busy||job.active||installQueueRunning){installBusyNotice();return;}
  const selected=qa('tbody tr').filter(tr=>tr.querySelector('input:checked')).map(tr=>rows.find(r=>r.id===tr.dataset.id)).filter(r=>r&&!r.readonly&&r.available!==false&&(!removing||r.installed&&r.removable!==false));
  if(!selected.length){message('请先选择项目');return}
  if(removing&&!await window.PaperBridgeConfirm.ask(engine==='windows'?'移除所选 Windows OCR 组件？不会移除语言基础组件或键盘。':'从磁盘删除所选模型文件？需要时可重新下载。'))return;
  if(category==='ocr'&&engine==='windows'&&!removing&&!await window.PaperBridgeConfirm.ask('安装所选 Windows OCR 组件？Windows 会要求管理员确认，并按需安装同语言的基础组件。'))return;
  const chosenCategory=category,chosenEngine=engine;
  if(!removing&&chosenEngine==='easyocr'&&!inventory.easyocr&&selected.some(r=>r.kind!=='engine')&&!selected.some(r=>r.kind==='engine')){message('请先选择并安装 EasyOCR 引擎',true);return;}
  await syncJob();if(busy||job.active||installQueueRunning){installBusyNotice();return;}
  installQueueRunning=!removing;try{await task(async()=>{
   if(chosenCategory==='ocr'&&chosenEngine==='windows'){message('等待 Windows 管理员确认…');const result=await invoke('model_tool',{action:removing?'windows_remove':'windows_install',language:selected.map(r=>r.id).join(',')});const text=result.restart_required?'Windows OCR 操作完成，需要重启系统':removing?'所选 Windows OCR 组件已移除':'所选 Windows OCR 组件已安装';notify(text);return{message:text};}
   for(const r of selected){
    if(chosenCategory==='translation'&&chosenEngine==='argos'){await invoke('models',{action:removing?'remove':'install',pair:r.pair,refresh:false});continue;}
    if(removing){await invoke('remove_model',{engine:chosenEngine,component:r.id});continue;}
    if(r.installed)continue;
    await invoke('model_tool',{action:r.installAction,language:r.id});
   }
   notify(removing?'所选模型文件已删除':'所选项目已安装');
  },false);}finally{installQueueRunning=false;renderInstallButton();}
 }
 qa('[data-category]').forEach(b=>b.onclick=()=>{category=b.dataset.category;engine=category==='translation'?'hymt':'rapidocr';filter='all';q('.manager-search').value='';activate()});
 q('.manager-search').oninput=renderTable;q('[data-act=select-all]').onchange=e=>qa('tbody input:not(:disabled)').forEach(c=>c.checked=e.target.checked);
 q('[data-act=refresh]').onclick=async()=>{const button=q('[data-act=refresh]');if(button.getAttribute('aria-busy')==='true')return;button.setAttribute('aria-busy','true');const started=performance.now();try{const refreshed=await activate(true);if(refreshed!==false)notify('模型状态已刷新');}finally{await new Promise(resolve=>setTimeout(resolve,Math.max(0,250-(performance.now()-started))));button.removeAttribute('aria-busy')}};q('[data-act=install]').onclick=()=>selectedAction(false);q('[data-act=remove]').onclick=()=>selectedAction(true);
 function getView(){return{category,engine,filter,query:q('.manager-search').value,service,presetId,scrollTop:q('.manager-table-wrap').scrollTop}}
 function applyView(view={}){if(view.presetId!==undefined){presetId=String(view.presetId||'');presetDraft=null;}category=['ocr','translation','api'].includes(view.category)?view.category:'ocr';engine=view.engine;const choices=category==='translation'?['hymt','hymt3','argos']:['rapidocr','tesseract','easyocr','paddleocr','windows'];if(!choices.includes(engine))engine=choices[0];filter=['all','installed','available'].includes(view.filter)?view.filter:'all';service=Object.hasOwn(services,view.service)?view.service:'openai';q('.manager-search').value=String(view.query||'').slice(0,200);pendingScroll=Math.max(0,Number(view.scrollTop)||0);}
 q('[data-act=detach]').onclick=()=>invoke('open_model_manager',{view:getView()}).catch(e=>notify('无法打开模型管理',true,String(e)));
 if(standalone)q('[data-act=detach]').hidden=true;
 window.__TAURI__.event?.listen('model-progress',e=>{if(job.active){renderJob();return}if(busy){const p=e.payload,bar=q('.manager-progress');bar.hidden=false;if(Number(p.total)>0){bar.max=p.total;bar.value=Math.min(p.downloaded||0,p.total)}else bar.removeAttribute('value');message(p.message||`正在下载 ${(p.downloaded/1048576).toFixed(1)} MB${p.total?' / '+(p.total/1048576).toFixed(1)+' MB':''}`)}});
 window.__TAURI__.event?.listen('api-presets-changed',e=>{inventory.api_presets=e.payload.presets||[];if(category==='api'&&!apiBusy)renderApi()});
 window.addEventListener('paddleocr-options-updated',e=>{inventory={...inventory,...e.detail,paddleocr_info:e.detail};if(category==='ocr'&&engine==='paddleocr'&&!busy)render();});
 window.PaperBridgeModels={activate,backgroundNotice(){if(job.active||installQueueRunning)window.notifyUser?.(job.status==='paused'||job.status==='pausing'?'下载已暂停，进度保留在后台':'下载与安装将在后台继续',{detail:job.target||job.progress?.file||'可重新打开模型管理查看进度',level:'info'});},openApi(engine){category='api';if(engine?.startsWith('preset:')){presetId=engine.slice(7);presetDraft=null;}activate()},reset(){filter='all';q('.manager-search').value='';if(loaded)renderTable()}};
 syncJob();
 if(standalone)(async()=>{let received=false;await window.__TAURI__.event?.listen('model-manager-view',e=>{received=true;applyView(e.payload);activate()});const view=await invoke('model_manager_view').catch(()=>({}));if(!received){applyView(view||{});activate()}})();
})();
