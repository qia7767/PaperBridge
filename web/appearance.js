(() => {
  let sequence = 0, nativeTheme = null;
  function apply(config) {
    window.paperbridgeConfig = { ...window.paperbridgeConfig, ...config };
    const theme = config.theme || 'light';
    const resolved = theme === 'dark' || theme === 'system' && matchMedia('(prefers-color-scheme:dark)').matches ? 'dark' : 'light';
    const root = document.documentElement;
    if (root.dataset.theme !== resolved) root.dataset.theme = resolved;
    const size = (config.font_size || 14) + 'px';
    if (root.style.getPropertyValue('--paperbridge-font-size') !== size) root.style.setProperty('--paperbridge-font-size', size);
    try { if (localStorage.getItem('paperbridge-theme') !== theme) localStorage.setItem('paperbridge-theme', theme); } catch {}
    if (nativeTheme !== resolved) {
      nativeTheme = resolved;
      window.__TAURI__?.core.invoke('set_window_appearance', { theme: resolved }).catch(() => { nativeTheme = null; });
    }
  }
  window.PaperBridgeAppearance = { apply, async refresh() {
    const ticket = ++sequence;
    try { const config = await window.PaperBridgeSettings.read(); if (ticket === sequence) apply(config); } catch {}
  }};
  window.__TAURI__?.event?.listen('appearance-changed', event => { sequence++; apply(event.payload); });
  window.PaperBridgeAppearance.refresh();
  window.addEventListener('focus', () => window.PaperBridgeAppearance.refresh());
  matchMedia('(prefers-color-scheme:dark)').addEventListener('change', () => window.PaperBridgeAppearance.refresh());
})();
