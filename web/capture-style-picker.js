(function(){
 const select=document.getElementById('capture-line-style'),group=document.getElementById('capture-line-options'),width=document.getElementById('capture-line-width');
 const buttons=[];
 for(const option of select.options){
  const button=document.createElement('button');button.type='button';button.className='line-style-option';button.dataset.lineStyle=option.value;button.setAttribute('role','radio');button.setAttribute('aria-label',option.textContent);button.title=option.textContent;
  button.innerHTML='<svg viewBox="0 0 48 20" aria-hidden="true"><line x1="4" x2="44" y1="10" y2="10"/></svg>';
  window.PaperBridgeBorder.paint(button.querySelector('line'),{capture_line_style:option.value,capture_line_width:2});
  button.onclick=()=>{select.value=option.value;select.dispatchEvent(new Event('change',{bubbles:true}));};
  button.onkeydown=e=>{let next;if(e.key==='ArrowRight'||e.key==='ArrowDown')next=(buttons.indexOf(button)+1)%buttons.length;else if(e.key==='ArrowLeft'||e.key==='ArrowUp')next=(buttons.indexOf(button)+buttons.length-1)%buttons.length;else if(e.key==='Home')next=0;else if(e.key==='End')next=buttons.length-1;else return;e.preventDefault();buttons[next].click();buttons[next].focus();};
  buttons.push(button);group.append(button);
 }
 function sync(){for(const button of buttons){const selected=button.dataset.lineStyle===select.value;button.setAttribute('aria-checked',String(selected));button.tabIndex=selected?0:-1;}}
 for(const event of ['change','input'])select.addEventListener(event,sync);
 const descriptor=Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype,'value');Object.defineProperty(select,'value',{get(){return descriptor.get.call(this)},set(value){descriptor.set.call(this,value);sync();}});
 for(const [id,step]of [['capture-width-minus',-1],['capture-width-plus',1]])document.getElementById(id).onclick=()=>{width.value=Math.max(1,Math.min(6,(Number(width.value)||2)+step));width.dispatchEvent(new Event('input',{bubbles:true}));};
 sync();
})();
