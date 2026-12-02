(function(){
 const $=id=>document.getElementById(id),invoke=window.__TAURI__.core.invoke;
 for(const[id,value]of [['dynamic-source','en'],['dynamic-target','zh'],['dynamic-quick-source','en'],['dynamic-quick-target','zh']]){for(const l of PAPERBRIDGE_LANGUAGES){const o=document.createElement('option');o.value=l.code;o.textContent=l.name;$(id).append(o)}$(id).value=value;languagePicker($(id));}
 function sync(){for(const side of ['source','target'])$('dynamic-quick-'+side).value=$('dynamic-'+side).value;}
 for(const side of ['source','target']){for(const prefix of ['dynamic-','dynamic-quick-'])$(prefix+side).addEventListener('change',()=>{const other=prefix==='dynamic-'?'dynamic-quick-':'dynamic-';$(other+side).value=$(prefix+side).value;});}
 languagePicker($('dynamic-capture-scope'),{flags:false});
 function syncReuse(value){$('reuse-dynamic-window').checked=value;$('reuse-dynamic-window-tools').checked=value;}
 for(const id of ['reuse-dynamic-window','reuse-dynamic-window-tools'])$(id).addEventListener('change',()=>syncReuse($(id).checked));
 const interval=window.PaperBridgeInterval($('dynamic-interval-setting'),{id:'dynamic-scan'});
 function read(c){syncDynamicShortcut(c.dynamic_capture_hotkey??'Ctrl+Alt+Enter');$('dynamic-capture-scope').value=c.dynamic_capture_scope||'last';syncReuse(c.reuse_dynamic_window!==false);$('dynamic-source').value=c.dynamic_source_language||'en';$('dynamic-target').value=c.dynamic_target_language||'zh';interval.set(c.dynamic_interval||2000);$('dynamic-initial-translate').checked=c.dynamic_initial_translate===true;$('dynamic-pause-inactive').checked=c.dynamic_pause_inactive!==false;sync()}
 function values(){return {dynamic_initial_translate:$('dynamic-initial-translate').checked,dynamic_capture_hotkey:$('key-dynamic-refresh-setting').value,dynamic_capture_scope:$('dynamic-capture-scope').value,reuse_dynamic_window:$('reuse-dynamic-window').checked,dynamic_source_language:$('dynamic-source').value,dynamic_target_language:$('dynamic-target').value,dynamic_interval:interval.get(),dynamic_pause_inactive:$('dynamic-pause-inactive').checked}}
 const swap=()=>{const v=$('dynamic-source').value;$('dynamic-source').value=$('dynamic-target').value;$('dynamic-target').value=v;sync()};
 for(const id of ['dynamic-swap','dynamic-quick-swap'])$(id).onclick=swap;
 $('dynamic-select').onclick=async()=>{try{const v=values();if(v.dynamic_source_language===v.dynamic_target_language)throw Error('原文和译文语言不能相同');await invoke('save_settings',{values:v});$('settings-dialog').close();await invoke('perform_action',{action:'dynamic_select'})}catch(e){window.notifyUser?.('无法启动实时翻译',{level:'error',detail:String(e)})}};
 $('dynamic-help').onclick=()=>window.notifyUser?.('框选要持续翻译的屏幕文字',{detail:'选区确认后打开小窗；可选择是否立即翻译第一次。自动间隔开关按小窗打开选项恢复，默认关闭。也可随时手动翻译，间隔和选区均可调整。',duration:9000});
 window.PaperBridgeDynamic={read,values};
})();
