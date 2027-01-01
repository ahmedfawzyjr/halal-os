/** The first questions: asked once, in the chosen language, and the answers are kept. */
const assert = require('assert');
const http = require('http');
const path = require('path');
const { spawn } = require('child_process');
const { chromium } = require('playwright');

const PORT = 3401;
let passed = 0, failed = 0;
async function test(name, fn) {
  try { await fn(); passed++; console.log(`  ✔ ${name}`); } catch (e) { failed++; console.error(`  ✖ ${name}: ${e.message}`); }
}
const up = () => new Promise((resolve) => { http.get(`http://127.0.0.1:${PORT}/`, (r) => { r.resume(); resolve(true); }).on('error', () => resolve(false)); });

(async () => {
  const server = spawn(process.execPath, [path.join(__dirname, '..', 'desktop-shell.js'), '--port', String(PORT)], { stdio: 'ignore' });
  for (let i = 0; i < 50 && !(await up()); i++) await new Promise((r) => setTimeout(r, 100));
  const browser = await chromium.launch();
  const page = await (await browser.newContext({ serviceWorkers: 'block' })).newPage();
  page.setDefaultTimeout(8000);
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  await page.route('https://**', (route) => route.abort());
  await page.goto(`http://127.0.0.1:${PORT}/`);
  const next = () => page.click('#setup-next-btn');

  await test('every offered language works', async () => {
    await page.waitForSelector('#setup-wizard.active');
    await page.waitForSelector('#boot-screen', { state: 'hidden' });
    for (const option of await page.locator('#slide-lang .setup-btn-option').all()) await option.click();
    await page.getByLabel('Choose Arabic RTL').click();
    assert.strictEqual(await page.getAttribute('#setup-wizard', 'dir'), 'rtl');
  });
  await test('the answers reach the desktop', async () => {
    await next();
    await page.locator('#slide-prayer .setup-checkbox-item').nth(4).click();
    await next();
    assert.match(await page.textContent('#slide-privacy'), /متوقفة حتى تسجّل الدخول/);
    await next(); await next();
    await page.waitForSelector('#desktop-shell.active');
    assert.strictEqual(await page.getAttribute('html', 'lang'), 'ar');
  });
  await test('after a restart nothing is asked again, and place and method are kept', async () => {
    await page.evaluate(() => { document.getElementById('settings-lat').value = '21.4225'; document.getElementById('settings-lng').value = '39.8262'; updateSystemCoordinates(); });
    const before = await page.evaluate(() => JSON.stringify(prayerSchedule));
    await page.reload();
    await page.waitForSelector('#boot-screen', { state: 'hidden' });
    assert.ok(!(await page.locator('#setup-wizard.active').count()));
    assert.deepStrictEqual(await page.evaluate(() => [document.documentElement.lang, document.documentElement.dir, setupState.prayerMethod, setupState.latitude]), ['ar', 'rtl', 'makkah', 21.4225]);
    assert.strictEqual(await page.evaluate(() => JSON.stringify(prayerSchedule)), before);
  });
  await test('no script error', () => assert.deepStrictEqual(errors, []));

  await browser.close();
  server.kill();
  console.log(`\nSummary: ${passed} Passed, ${failed} Failed`);
  process.exit(failed ? 1 : 0);
})();
