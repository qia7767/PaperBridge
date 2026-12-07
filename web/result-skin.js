(()=>{const S=PaperBridgePopupStyle,T=PaperBridgeToolbar,main=document.querySelector('.result-main'),source=document.getElementById('toggle-source'),pin=document.getElementById('pin');let configured=false,config={},configRevision=0,immersive=false,received=false,skinKey='',immersionReady=false,shadow=null,shadowTask=Promise.resolve();const originals=new Map();const actions=document.createElement('div');actions.className='immersive-actions';actions.hidden=true;main.querySelector('.result-toolbar').append(actions);
 const button=document.createElement('button');button.id='result-immersive';button.type='button';button.className='vector-button';button.innerHTML=S.icons.immersive;button.setAttribute('aria-pressed','false');
 const settings=document.createElement('button');settings.id='result-settings';settings.type='button';settings.className='vector-button';settings.title='小窗设置';settings.setAttribute('aria-label','小窗设置');settings.innerHTML=S.icons.settings;(source||pin).before(button,settings);
 function style(){if(!configured||!document.body.dataset.resultMode)return;const kind=T.mode(document.body.dataset.resultMode),key=JSON.stringify([kind,document.documentElement.dataset.theme,config.result_styles]);if(skinKey===key)return;skinKey=key;const selected=S.clean(config.result_styles)[kind];S.apply(main,selected);if(shadow!==selected.window_shadow){shadow=selected.window_shadow;shadowTask=window.__TAURI__.core.invoke('result_set_shadow',{enabled:shadow}).catch(()=>{shadow=null})}}
 function toggle(value,save=false){
  if(immersionReady&&immersive===!!value)return;immersionReady=true;immersive=!!value;
  main.classList.toggle('immersive',immersive);button.setAttribute('aria-pressed',String(immersive));
  button.title=immersive?'退出沉浸模式（Esc）':'沉浸模式：隐藏语言行与多余控件，正文操作移到标题栏';button.setAttribute('aria-label',immersive?'退出沉浸模式':'沉浸模式');
  for(const card of document.querySelectorAll('.result-card')){
   const side=card.id==='source-card'?'source':'target';let group=actions.querySelector('.immersive-'+side+'-actions');
   if(!group){group=document.createElement('div');group.className='immersive-action-group immersive-'+side+'-actions';actions.append(group)}
   if(immersive){for(const el of card.querySelectorAll('.result-caption>.vector-button')){if(!originals.has(el)){const marker=document.createComment('caption action');el.before(marker);originals.set(el,marker)}group.append(el)}}
  }
  if(!immersive)for(const [el,marker]of originals)if(marker.parentNode)marker.after(el);
  actions.hidden=!immersive;T.reflow(main.querySelector('.result-toolbar'));
  if(save)window.__TAURI__.core.invoke('result_save_options',{options:{immersive}}).then(()=>window.PaperBridgeToolbarRender?.updateConstraints(true)).catch(e=>window.notifyUser?.(String(e),{level:'error'}));
 }
 window.PaperBridgeResultSkin={async configure(c){configRevision++;configured=true;config=c;style();await shadowTask;}};
 button.onclick=()=>toggle(!immersive,true);settings.onclick=()=>window.__TAURI__.core.invoke('open_settings_window',{page:'windows',view:{kind:T.mode(document.body.dataset.resultMode)}}).catch(e=>window.notifyUser?.('无法打开设置窗口',{level:'error',detail:String(e)}));
 window.addEventListener('keydown',e=>{if(immersive&&e.key==='Escape'){e.preventDefault();e.stopImmediatePropagation();toggle(false,true);button.focus()}},true);
 window.addEventListener('result-options-ready',e=>{received=true;toggle(e.detail?.immersive===true);style()});window.addEventListener('paperbridge-language-changed',()=>toggle(immersive));
 window.__TAURI__.event?.listen('result-settings',e=>{configRevision++;configured=true;config={...config,...e.payload};style()});const initialRevision=configRevision;window.PaperBridgeSettings.read().then(c=>{if(initialRevision!==configRevision)return;configured=true;config=c;if(!received)toggle(S.clean(c.result_styles)[T.mode(document.body.dataset.resultMode)].immersive_default);style()});new MutationObserver(()=>style()).observe(document.documentElement,{attributes:true,attributeFilter:['data-theme']});new MutationObserver(()=>{style();toggle(immersive)}).observe(document.body,{attributes:true,attributeFilter:['data-result-mode']});if(typeof optionsReady!=='undefined'&&optionsReady){received=true;toggle(payload?.window_options?.immersive===true)}else toggle(false);style();PaperBridgeToolbarRender?.apply();
})();
