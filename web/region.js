// Native OS tracking plus an active frame clock during the held-button gesture.
let regionGesture=null,regionFrame=0,regionSequence=0;
function regionTick(now){regionFrame=0;if(!regionGesture)return;regionGesture.timing.frame(now);regionFrame=requestAnimationFrame(regionTick);}
function endRegion(gesture){if(!regionGesture||regionGesture.id!==gesture)return;regionGesture.timing.end();regionGesture=null;cancelAnimationFrame(regionFrame);regionFrame=0;}
document.body.addEventListener('pointerdown',async e=>{
 if(regionGesture||e.button!==0||e.detail>1)return;
 const edge=e.target.closest('[data-edge]')?.dataset.edge||'move',id=Date.now().toString(36)+'-'+(++regionSequence);
 e.preventDefault();e.stopPropagation();regionGesture={id,timing:PaperBridgeInteractionTiming(edge==='move'?'region-move':'region-resize')};regionFrame=requestAnimationFrame(regionTick);
 try{const state=await window.__TAURI__.core.invoke('dynamic_region_action',{edge,gesture:id});if(!state?.tracking)endRegion(id)}
 catch(error){endRegion(id);console.error('Region drag failed',error)}
});
window.__TAURI__.event?.listen('region-drag-ended',e=>endRegion(e.payload.gesture));
// Entering the OS move loop releases WebView pointer capture. Its synthetic
// cancel/up events are not the physical release; the native watcher ends us.
window.addEventListener('pagehide',()=>{if(regionGesture)endRegion(regionGesture.id)});
window.PaperBridgeSettings.read().then(c=>window.PaperBridgeBorder.attachEdges(document.getElementById('region'),c)).catch(()=>window.PaperBridgeBorder.attachEdges(document.getElementById('region')));
window.__TAURI__.event?.listen('capture-style-changed',e=>window.PaperBridgeBorder.attachEdges(document.getElementById('region'),e.payload));
