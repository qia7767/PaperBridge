// The OS tracks the pointer directly. Per-move JS -> IPC -> window geometry
// roundtrips add visible latency, especially with a transparent resizing webview.
let regionDragging=false;
document.body.addEventListener('pointerdown',async e=>{
 if(regionDragging||e.button!==0||e.detail>1)return;
 const edge=e.target.closest('[data-edge]')?.dataset.edge||'move';
 e.preventDefault();e.stopPropagation();regionDragging=true;
 try{await window.__TAURI__.core.invoke('dynamic_region_action',{edge})}
 catch(error){console.error('Region drag failed',error)}finally{regionDragging=false}
});

window.PaperBridgeSettings.read().then(c=>window.PaperBridgeBorder.attachEdges(document.getElementById('region'),c)).catch(()=>window.PaperBridgeBorder.attachEdges(document.getElementById('region')));
window.__TAURI__.event?.listen('capture-style-changed',e=>window.PaperBridgeBorder.attachEdges(document.getElementById('region'),e.payload));
