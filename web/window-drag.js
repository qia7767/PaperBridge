// Keep pointer capture in the WebView; coalesce native geometry changes instead of entering a modal OS move loop.
window.PaperBridgeDrag=function(element,edgeForEvent){
 let gesture=null,pending=null,sending=false;
 async function flush(){if(sending)return;sending=true;try{while(pending){const next=pending;pending=null;await window.__TAURI__.core.invoke('drag_window',next);}}catch(e){pending=null;}finally{sending=false;}}
 element.addEventListener('pointerdown',e=>{const edge=edgeForEvent(e);if(e.button!==0||!edge||e.detail>1)return;e.preventDefault();e.stopPropagation();element.setPointerCapture(e.pointerId);gesture={pointer:e.pointerId,x:e.screenX,y:e.screenY,edge,started:false};});
 function move(e,end){if(!gesture||gesture.pointer!==e.pointerId)return;const g=gesture,dx=e.screenX-g.x,dy=e.screenY-g.y;if(g.started||Math.abs(dx)+Math.abs(dy)>2){const alreadyPendingStart=pending?.start===true;pending={dx,dy,edge:g.edge,start:!g.started||alreadyPendingStart,end};g.started=true;flush();}if(end){gesture=null;if(element.hasPointerCapture(e.pointerId))element.releasePointerCapture(e.pointerId);}}
 element.addEventListener('pointermove',e=>move(e,false));element.addEventListener('pointerup',e=>move(e,true));element.addEventListener('pointercancel',e=>move(e,true));
};
