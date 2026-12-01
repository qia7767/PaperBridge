window.PaperBridgeDrag(document.body,e=>e.target.dataset.edge||'move');

window.PaperBridgeSettings.read().then(c=>window.PaperBridgeBorder.attach(document.getElementById('region'),c)).catch(()=>window.PaperBridgeBorder.attach(document.getElementById('region')));
window.__TAURI__.event?.listen('capture-style-changed',e=>window.PaperBridgeBorder.attach(document.getElementById('region'),e.payload));
