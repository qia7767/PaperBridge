// Shared seconds control for settings and live translation. Values exposed to the core are milliseconds.
window.PaperBridgeInterval=function(host,{id,value=2000,onchange=()=>{}}={}){
 host.classList.add('interval-control');host.setAttribute('role','group');host.setAttribute('aria-label','检测间隔');host.title='检测间隔：0.5–60 秒；可直接输入，或用方向键每次调整 0.1 秒';
 host.innerHTML='<button type="button" class="interval-step" aria-label="缩短检测间隔" title="缩短 0.1 秒"><svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3 8h10"/></svg></button><span class="interval-reading"><input class="interval-value" type="text" inputmode="decimal" role="spinbutton" aria-label="检测间隔（秒）" aria-valuemin="0.5" aria-valuemax="60" autocomplete="off" spellcheck="false"><span class="interval-unit">秒</span></span><button type="button" class="interval-step" aria-label="延长检测间隔" title="延长 0.1 秒"><svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3 8h10M8 3v10"/></svg></button>';
 const input=host.querySelector('input'),buttons=host.querySelectorAll('button');if(id)input.id=id;let current=2000;
 const normalize=ms=>Math.max(500,Math.min(60000,Math.round(ms/100)*100));
 function fitValue(){input.style.setProperty('--interval-value-width',(Math.max(3,Math.min(4,input.value.length))-.5)+'ch');}
 function render(force=false){if(force||document.activeElement!==input)input.value=(current/1000).toFixed(1);fitValue();input.setAttribute('aria-valuenow',String(current/1000));buttons[0].disabled=current<=500;buttons[1].disabled=current>=60000;}
 function set(ms){if(Number.isFinite(Number(ms)))current=normalize(Number(ms));render();}
 function commit(ms){if(!Number.isFinite(ms)){render(true);return;}const next=normalize(ms),changed=next!==current;current=next;render(true);if(changed)onchange(current);}
 function typed(){const text=input.value.trim().replace(',','.');return /^(?:\d+\.?\d*|\.\d+)$/.test(text)?Number(text)*1000:NaN;}
 buttons[0].onclick=()=>commit(current-100);buttons[1].onclick=()=>commit(current+100);
 input.addEventListener('input',fitValue);
 input.addEventListener('change',()=>commit(typed()));input.addEventListener('blur',()=>commit(typed()));
 input.addEventListener('keydown',e=>{if(e.key==='Enter'){e.preventDefault();commit(typed());input.blur();}else if(e.key==='Escape'){e.preventDefault();e.stopPropagation();render(true);input.blur();}else if(['ArrowUp','ArrowDown'].includes(e.key)){e.preventDefault();commit(current+(e.key==='ArrowUp'?100:-100));}});
 set(value);return{set,get:()=>current,input};
};
