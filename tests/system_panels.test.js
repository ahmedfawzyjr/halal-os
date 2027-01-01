/** Settings show the real machine, and the store never claims an install that did not happen. */
const assert = require('assert');
const fs = require('fs');
const http = require('http');
const path = require('path');
const vm = require('vm');
const { spawn } = require('child_process');
const { parseWifi, parseBluetooth } = require('../system-info');

const root = path.join(__dirname, '..');
const app = fs.readFileSync(path.join(root, 'app.js'), 'utf8');
let passed = 0, failed = 0;
async function test(name, fn) {
  try { await fn(); passed++; console.log(`  ✔ ${name}`); } catch (e) { failed++; console.error(`  ✖ ${name}: ${e.message}`); }
}

const get = (port, headers = {}) => new Promise((resolve, reject) => {
  http.get({ host: '127.0.0.1', port, path: '/api/system/info', headers }, (res) => {
    let body = '';
    res.on('data', (c) => { body += c; }).on('end', () => resolve({ status: res.statusCode, headers: res.headers, body }));
  }).on('error', reject);
});

/** The store part of app.js with a fake service behind fetch. */
function store(replies) {
  const source = app.slice(app.indexOf('const storeJobs = new Map()'), app.indexOf('async function submitDeveloperApp'));
  const context = vm.createContext({
    Map, String, Boolean, JSON, Promise, renders: 0, escapeHtml: (s) => String(s),
    storeCatalogCache: [{ id: '10', name: 'GIMP', installed: false, source: { type: 'apt' } }],
    setTimeout: (fn) => fn(),
    fetch: async () => { const r = replies.shift(); if (!r) throw new Error('offline'); return { ok: r.ok !== false, status: r.status || 200, json: async () => r.body }; },
  });
  vm.runInContext(source.replace(/function renderHalalStoreCatalog[\s\S]*?\n}\n/, 'function renderHalalStoreCatalog() {}\n'), context);
  return context;
}
const installed = (c) => vm.runInContext('storeCatalogCache[0].installed', c);
const button = (c) => vm.runInContext('storeButton(storeCatalogCache[0])', c);

(async () => {
  await test('Wi-Fi list: one row per name, connected first, colons in names kept', () => {
    assert.deepStrictEqual(parseWifi('*:Home\\:5G:70:WPA2\n :Home\\:5G:90:WPA2\n :Cafe:95:\n ::40:WPA2\n'), [
      { ssid: 'Home:5G', signal: 70, security: 'WPA2', connected: true },
      { ssid: 'Cafe', signal: 95, security: 'Open', connected: false },
    ]);
    assert.strictEqual(parseWifi(null), null);
  });
  await test('Bluetooth marks connected devices', () => {
    assert.deepStrictEqual(parseBluetooth('Device AA:BB My Mouse\nDevice CC:DD Phone\n', 'Device AA:BB My Mouse\n').map((d) => d.connected), [true, false]);
  });

  const port = 31877;
  const server = spawn(process.execPath, [path.join(root, 'desktop-shell.js'), '--port', String(port)], { stdio: 'ignore' });
  try {
    for (let i = 0; i < 50; i++) {
      try { await get(port); break; } catch { await new Promise((r) => setTimeout(r, 100)); }
    }
    await test('The shell server reports this machine', async () => {
      const r = await get(port);
      const info = JSON.parse(r.body);
      assert.strictEqual(r.status, 200);
      assert.strictEqual(info.kernel, require('os').release());
      assert.ok(info.disk.total > info.disk.free);
      assert.strictEqual(r.headers['access-control-allow-origin'], undefined);
    });
    await test('Other sites cannot read it', async () => {
      assert.strictEqual((await get(port, { 'Sec-Fetch-Site': 'cross-site' })).status, 403);
      assert.strictEqual((await get(port, { Host: 'evil.example' })).status, 403);
    });
  } finally {
    server.kill();
  }

  await test('A finished install shows as installed', async () => {
    const c = store([{ status: 202, body: { data: { id: '1', state: 'running' } } }, { body: { data: { id: '1', state: 'done', version: '2.10' } } }]);
    await vm.runInContext("installStoreApp('10')", c);
    assert.strictEqual(installed(c), true);
    assert.match(button(c), />Remove</);
  });
  await test('A failed install does not', async () => {
    const c = store([{ status: 202, body: { data: { id: '1', state: 'running' } } }, { body: { data: { id: '1', state: 'failed', error: 'no space' } } }]);
    await vm.runInContext("installStoreApp('10')", c);
    assert.strictEqual(installed(c), false);
    assert.match(button(c), /no space/);
  });
  await test('Without the store service nothing is installed', async () => {
    const c = store([]);
    await vm.runInContext("installStoreApp('10')", c);
    assert.strictEqual(installed(c), false);
    assert.match(button(c), /role="alert"/);
  });
  await test('No made-up firewall log, ratings or network numbers remain', () => {
    const html = fs.readFileSync(path.join(root, 'index.html'), 'utf8');
    for (const fake of ['sampleTrackers', 'simulated: true', 'rating: 4', 'net-stat-']) assert(!app.includes(fake), `app.js still has ${fake}`);
    for (const fake of ['Halal-Home-5GHz', 'Sony WH', 'Samsung 970', 'RTX 4060']) assert(!html.includes(fake), `index.html still has ${fake}`);
  });
  await test('Each settings button has a page in halal-settings', () => {
    const ui = fs.readFileSync(path.join(root, 'system.js'), 'utf8');
    const script = fs.readFileSync(path.join(root, 'infrastructure/iso_root/usr/local/bin/halal-settings'), 'utf8');
    for (const [, page] of ui.matchAll(/settingsButton\('(\w+)'/g)) assert(new RegExp(`^\\s+(\\w+\\|)*${page}(\\|\\w+)*\\)`, 'm').test(script), page);
  });

  console.log(`\nSummary: ${passed} passed, ${failed} failed.`);
  process.exit(failed ? 1 : 0);
})();
