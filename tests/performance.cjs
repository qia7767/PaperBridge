// Headless webview checks. All IPC is mocked; no desktop, model or remote service is opened.
const assert = require('node:assert/strict');
const path = require('node:path');
const {pathToFileURL} = require('node:url');
const {chromium} = require('playwright-core');
const {prepare} = require('./fixtures/mock-tauri.cjs');
const base = pathToFileURL(path.resolve(__dirname, '../web') + path.sep).href;
const browserPath = process.env.PLAYWRIGHT_BROWSER || 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe';

(async () => {
  const browser = await chromium.launch({executablePath: browserPath, headless: true});
  const errors = [];
  try {
    const page = await browser.newPage({viewport: {width: 1100, height: 740}});
    page.on('pageerror', e => errors.push(String(e)));
    await prepare(page, 'en');
    await page.addInitScript(() => {
      cfg.translator_engine = 'hymt';
      window.bank = {groups: ['Physics'], enabled: true, use_memory: true, active_group: 'Physics',
        learn_edits: false, terms: [], memories: [], folder_directory: ''};
      const invoke = __TAURI__.core.invoke;
      __TAURI__.core.invoke = async (cmd, args) => {
        if (cmd === 'get_settings') await new Promise(r => setTimeout(r, 25));
        if (cmd === 'glossary_action' && args.action === 'directory_info') {
          calls.push({cmd, args}); return {path: '/isolated/termbases', is_default: true};
        }
        if (cmd === 'glossary_action' && args.action === 'page') {
          calls.push({cmd, args});
          await new Promise(r => setTimeout(r, 30));
          const q = args.value, size = q.page_size, start = (q.page - 1) * size;
          const terms = Array.from({length: size}, (_, i) => ({id: String(start + i),
            source: 'term ' + (start + i), target: 'translation ' + (start + i),
            source_language: 'en', target_language: 'zh', group: 'Physics', enabled: true}));
          return {...bank, terms, page_data: {page: q.page, pages: Math.ceil(10000 / size), page_size: size, total: 10000}};
        }
        return invoke(cmd, args);
      };
    });
    await page.goto(base + 'index.html');
    await page.waitForFunction(() => PaperBridgeI18n.language === 'en');
    await page.click('#settings');
    await page.click('#tab-general');
    assert.equal(await page.locator('tr[data-control]').count(), 0, 'Toolbar editor should be lazy');
    const sharedReads = await page.evaluate(async () => {
      await new Promise(r => setTimeout(r, 80));
      const before = calls.filter(c => c.cmd === 'get_settings').length;
      const configs = await Promise.all(Array.from({length: 20}, () => PaperBridgeSettings.read()));
      configs[0].theme = 'caller-only';
      return {count: calls.filter(c => c.cmd === 'get_settings').length - before, isolated: configs[1].theme !== 'caller-only'};
    });
    assert.deepEqual(sharedReads, {count: 1, isolated: true});
    const repeatedLocaleEvents = await page.evaluate(() => {
      let events = 0;
      const count = () => events++;
      window.addEventListener('paperbridge-language-changed', count);
      for (let i = 0; i < 100; i++) PaperBridgeI18n.setLanguage('en');
      window.removeEventListener('paperbridge-language-changed', count);
      return events;
    });
    assert.equal(repeatedLocaleEvents, 0);
    await page.click('#tab-windows');
    await page.waitForSelector('tr[data-control]');
    assert.ok(await page.locator('tr[data-control]').count() >= 10);
    await page.click('#tab-terms');
    await page.waitForFunction(() => document.querySelectorAll('.terms-item').length === 20);
    await page.locator('#terms-page-size').locator('..').locator('.language-trigger').click();
    await page.locator('#terms-page-size').locator('..').locator('[data-value="5"]').click();
    await page.waitForFunction(() => document.querySelectorAll('.terms-item').length === 5);
    await page.click('#terms-next');
    await page.waitForFunction(() => document.querySelector('#terms-page').value === '2');
    assert.equal(await page.locator('.terms-item').count(), 5);
    assert.match(await page.locator('.terms-item').first().innerText(), /term 5\b/);
    const state = await page.evaluate(() => ({
      fullStoreRequests: calls.filter(c => c.cmd === 'glossary_action' && c.args.action === 'state').length,
      modelLoads: calls.filter(c => c.cmd === 'model_control' && c.args.action === 'load').length,
      pageSizes: calls.filter(c => c.cmd === 'glossary_action' && c.args.action === 'page').map(c => c.args.value.page_size),
    }));
    assert.equal(state.fullStoreRequests, 0);
    assert.equal(state.modelLoads, 0);
    assert.ok(state.pageSizes.includes(5));
    await page.click('#tab-tools');
    await page.click('#author-home');
    assert.ok(await page.evaluate(() => calls.some(c => c.cmd === 'open_author_page')));
    assert.deepEqual(errors, []);
    console.log('PASS: shared settings reads, unchanged locale no-op, lazy toolbar editor, bounded paged IPC, no model loads on browsing, author command.');
  } finally { await browser.close(); }
})().catch(e => {console.error(e); process.exit(1);});
