// Keep number steppers visible on WebView2, including when the field is not hovered.
(()=>{
 function attach(input){
  if(input.closest('.number-control'))return input.parentElement;
  const wrapper=document.createElement('span');wrapper.className='number-control';
  input.before(wrapper);wrapper.append(input);const buttons=[];
  for(const [direction,label]of [[1,'增加数值'],[-1,'减少数值']]){
   const b=document.createElement('button');b.type='button';b.className='number-step';b.dataset.step=direction;
   b.innerHTML='<svg viewBox="0 0 16 12" aria-hidden="true"><path d="'+(direction>0?'m4 8 4-4 4 4':'m4 4 4 4 4-4')+'"/></svg>';
   b.title=window.PaperBridgeI18n?.t(label)||label;b.setAttribute('aria-label',b.title);
   b.onclick=()=>{if(input.disabled||input.readOnly)return;const previous=input.value;
    if(direction>0)input.stepUp();else input.stepDown();
    if(input.value!==previous){input.dispatchEvent(new Event('input',{bubbles:true}));input.dispatchEvent(new Event('change',{bubbles:true}))}
    sync();input.focus({preventScroll:true});
   };wrapper.append(b);buttons.push(b);
  }
  function sync(){const value=input.valueAsNumber;for(const [i,b]of buttons.entries())b.disabled=input.disabled||input.readOnly||(Number.isFinite(value)&&(i===0&&input.max!==''&&value>=Number(input.max)||i===1&&input.min!==''&&value<=Number(input.min)))}
  input.addEventListener('input',sync);input.addEventListener('change',sync);sync();return wrapper;
 }
 window.PaperBridgeNumberControl={attach};
})();
