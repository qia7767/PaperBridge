async function prepare(page,initial='en',mode='text'){
 await page.addInitScript(({initial,mode})=>{
  window.calls=[];window.handlers={};window.emit=(n,payload)=>(handlers[n]||[]).forEach(fn=>fn({payload}));
  window.cfg={interface_language:initial,translator_engine:'preset:one',ocr_engine:'RapidOCR',api_presets:[{id:'one',name:'保存',provider:'openai-compatible',profile:{url:'https://example.test/v1',model:'test-model',vision:false}}],ocr_translate_source_language:'en',ocr_translate_target_language:'zh',selection_translate_source_language:'en',selection_translate_target_language:'zh',dynamic_source_language:'en',dynamic_target_language:'zh',platform:{windows_ocr:true},dynamic_capture_hotkey:'Ctrl+Alt+Enter',dynamic_capture_scope:'last',reuse_dynamic_window:true};
  window.job={id:'result-fixture',mode,source:'保存',translated:'取消',source_code:'en',target_code:'zh',engine:mode==='ocr_only'?'RapidOCR':'preset:one',ocr_image_token:'fixture-image',ocr_pending:false,pending:false,job_revision:0};
  window.__TAURI__={event:{listen:async(n,fn)=>{(handlers[n]||=[]).push(fn);return()=>{}}},core:{invoke:async(cmd,args)=>{
   calls.push({cmd,args});if(cmd==='get_settings'||cmd==='default_settings')return structuredClone(cfg);
   if(cmd==='save_settings'){Object.assign(cfg,args.values);emit('interface-language-changed',{language:cfg.interface_language});return;}
   if(cmd==='glossary_action')return{enabled:true,use_memory:true,learn_edits:false,active_group:'',terms:[],memories:[]};if(cmd==='model_states')return{};if(cmd==='get_result')return structuredClone(job);
   if(cmd==='dynamic_state')return{paused:true,manual_pending:false,manual_busy:false,interval:2000,region_visible:false};
   if(cmd==='popup_style_action'&&args.action==='fonts')return{families:['Arial','Microsoft YaHei UI','Yu Gothic','游明朝']};
   if(cmd==='settings_history_action'){
    const all=JSON.parse(localStorage.getItem('fixture-settings-history')||'{}'),h=all[args.scope]||={undo:[],redo:[],revision:0};let restore;
    if(args.action==='record'){const step=structuredClone(args.step),last=h.undo.at(-1);if(!h.redo.length&&last&&last.group===step.group&&last.kind===step.kind){for(const c of step.changes){const old=last.changes.find(x=>JSON.stringify(x.path)===JSON.stringify(c.path));if(old)old.after=c.after;else last.changes.push(c)}last.changes=last.changes.filter(c=>JSON.stringify(c.before)!==JSON.stringify(c.after));if(!last.changes.length)h.undo.pop()}else h.undo.push(step);h.redo=[];h.revision++}
    if(['undo','redo'].includes(args.action)){const redo=args.action==='redo',step=(redo?h.redo:h.undo).pop();if(step){(redo?h.undo:h.redo).push(step);h.revision++;restore={kind:step.kind,target:step.target,changes:step.changes.map(c=>({path:c.path,value:redo?c.after:c.before}))}}}
    localStorage.setItem('fixture-settings-history',JSON.stringify(all));const result={scope:args.scope,undo:h.undo.length,redo:h.redo.length,revision:h.revision,...restore};emit('settings-history-changed',result);return result;
   }
   if(cmd==='pick_screen_color')return window.mockPickedColor??'#2468ac';
   if(cmd==='color_pick_frame')return window.mockColorFrame;
   if(cmd==='model_manager_view')return{category:'ocr',engine:'tesseract',filter:'all'};
   if(cmd==='model_inventory')return{platform:'windows',rapidocr:true,easyocr:false,tesseract:'fixture',tesseract_languages:['eng'],windows_languages:['en-US'],api_presets:structuredClone(cfg.api_presets)};
   if(cmd==='install_job_state')return{active:false};if(cmd==='models'||cmd==='history')return[];
   if(cmd==='diagnostics')return{version:'test',os:'windows',arch:'x86_64',data_directory:'/isolated/test-data',translator_engine:'hymt',ocr_engine:'RapidOCR',runtime_installed:true,model_states:{hymt:'loaded',ocr:'unloaded'},hotkeys:{registered:[],errors:[]}};
   if(cmd==='get_capture')return{width:880,height:440,source:'en',target:'zh',mode:'dynamic',confirmation:'adjust',capture_line_style:'solid',capture_line_width:2};
   if(cmd==='document_workspaces')return[{id:'workspace-one',name:'保存',blocks:1}];
   if(cmd==='document_open'||cmd==='document_load')return{id:'workspace-one',name:'保存',blocks:[{text:'保存',translated:'取消',page:2}]};
   return{};
  }}};
 },{initial,mode});
}

module.exports={prepare};
