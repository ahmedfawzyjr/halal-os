/** The store window against the real store service. Needs Go and Playwright's Chromium. */
const assert = require('assert');
const fs = require('fs');
const http = require('http');
const os = require('os');
const path = require('path');
const { spawn, execFileSync } = require('child_process');
const { chromium } = require('playwright');

const ROOT = path.join(__dirname, '..');
const SHELL = 3399, STORE = 8381;
const work = fs.mkdtempSync(path.join(os.tmpdir(), 'halal-store-'));
const answers = (url) => new Promise((resolve) => { http.get(url, (r) => { r.resume(); resolve(true); }).on('error', () => resolve(false)); });
let passed = 0, failed = 0;
async function test(name, fn) {
  try { await fn(); passed++; console.log(`  ✔ ${name}`); } catch (e) { failed++; console.error(`  ✖ ${name}: ${e.message}`); }
}

(async () => {
  execFileSync('go', ['build', '-o', path.join(work, 'store'), '.'], { cwd: path.join(ROOT, 'app-store'), stdio: 'inherit' });
  const start = (command, args) => spawn(command, args, { cwd: ROOT, stdio: 'ignore' });
  const children = [
    start(path.join(work, 'store'), ['-port', String(STORE), '-data-dir', path.join(work, 'data')]),
    start(process.execPath, ['desktop-shell.js', '--port', String(SHELL)]),
  ];
  for (const url of [`http://127.0.0.1:${STORE}/health`, `http://127.0.0.1:${SHELL}/`]) for (let i = 0; i < 100 && !(await answers(url)); i++) await new Promise((r) => setTimeout(r, 100));
  const browser = await chromium.launch();
  const page = await (await browser.newContext({ serviceWorkers: 'block' })).newPage();
  page.setDefaultTimeout(10000);
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  let online = true;
  await page.route('https://**', (route) => route.abort());
  await page.route('http://127.0.0.1:8080/**', (route) => (online ? route.continue({ url: route.request().url().replace(':8080', `:${STORE}`) }) : route.abort()));
  await page.goto(`http://127.0.0.1:${SHELL}/`);
  await page.evaluate(() => {
    for (const id of ['boot-screen', 'setup-wizard']) document.getElementById(id).style.display = 'none';
    document.getElementById('desktop-shell').classList.add('active');
    openWindow('window-store');
  });
  const card = (name) => page.locator('.store-card', { hasText: name });

  await test('the catalog comes from the service', async () => {
    await card('GIMP').waitFor();
    assert.strictEqual(Number(await page.textContent('#store-total-count')), await page.locator('.store-card').count());
    await page.fill('#store-search-input', 'gimp');
    assert.strictEqual(await page.locator('.store-card').count(), 1);
  });
  await test('a failed install of a test version says why and changes nothing', async () => {
    await card('GIMP').getByRole('button', { name: 'Install test version' }).click();
    const reason = await card('GIMP').getByRole('alert').textContent();
    assert.match(reason, /halal-store-beta@gimp/); // no such unit on this computer
    assert.ok(await card('GIMP').getByRole('button', { name: 'Install', exact: true }).isEnabled());
  });
  await test('statistics are off until chosen, and the report is shown', async () => {
    await page.click('#store-tab-developer');
    const box = page.locator('#store-analytics-agree');
    assert.strictEqual(await box.isChecked(), false);
    await box.click();
    await page.waitForFunction(() => document.getElementById('store-analytics-agree').checked);
    const saved = JSON.parse(fs.readFileSync(path.join(work, 'data', 'analytics.json')));
    assert.strictEqual(saved.agreed, true);
    assert.match(await page.textContent('#store-analytics'), /No server is set/);
  });
  await test('without the service the window says so', async () => {
    online = false;
    await page.click('#store-tab-catalog');
    await page.reload();
    await page.waitForFunction(() => /does not answer/.test(document.querySelector('.store-empty')?.textContent));
  });
  await test('no script error', () => assert.deepStrictEqual(errors, []));

  await browser.close();
  children.forEach((c) => c.kill());
  fs.rmSync(work, { recursive: true, force: true });
  console.log(`\nSummary: ${passed} Passed, ${failed} Failed`);
  process.exit(failed ? 1 : 0);
})();
