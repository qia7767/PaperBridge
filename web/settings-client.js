// Share concurrent reads within one webview. Never share mutable objects with callers.
(()=>{let pending=null,revision=0;const invoke=window.__TAURI__.core.invoke;
function invalidate(){revision++;pending=null}
async function read(){if(!pending){const version=revision;const request=invoke('get_settings').then(value=>({value,version}));pending=request;request.finally(()=>{if(pending===request)pending=null}).catch(()=>{})}const result=await pending;if(result.version!==revision)return read();return structuredClone(result.value)}
window.PaperBridgeSettings={read,invalidate};for(const name of ['settings-page-saved','appearance-changed','api-presets-changed','interface-language-changed'])window.__TAURI__.event?.listen(name,invalidate);
})();
