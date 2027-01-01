/** The phone page: qibla through the camera, and zakat only with today's price. */
const assert = require('assert');
const http = require('http');
const path = require('path');
const { spawn } = require('child_process');
const { chromium } = require('playwright');

const PORT = 3402;
let passed = 0, failed = 0;
async function test(name, fn) {
  try { await fn(); passed++; console.log(`  ✔ ${name}`); } catch (e) { failed++; console.error(`  ✖ ${name}: ${e.message}`); }
}
const up = () => new Promise((resolve) => { http.get(`http://127.0.0.1:${PORT}/`, (r) => { r.resume(); resolve(true); }).on('error', () => resolve(false)); });

(async () => {
  const server = spawn(process.execPath, [path.join(__dirname, '..', 'desktop-shell.js'), '--port', String(PORT)], { stdio: 'ignore' });
  for (let i = 0; i < 50 && !(await up()); i++) await new Promise((r) => setTimeout(r, 100));
  const browser = await chromium.launch({ args: ['--use-fake-device-for-media-stream', '--use-fake-ui-for-media-stream'] });
  const context = await browser.newContext({ serviceWorkers: 'block', viewport: { width: 400, height: 800 }, geolocation: { latitude: 51.5074, longitude: -0.1278 }, permissions: ['geolocation', 'camera'] });
  const page = await context.newPage();
  page.setDefaultTimeout(8000);
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  await page.goto(`http://127.0.0.1:${PORT}/mobile/`);
  const turn = (alpha, absolute = true) => page.evaluate(([a, abs]) => window.dispatchEvent(new DeviceOrientationEvent('deviceorientationabsolute', { alpha: a, beta: 90, gamma: 0, absolute: abs })), [alpha, absolute]);

  await test('the camera shows the Kaaba only in its direction from here', async () => {
    await page.click('[data-tab="qibla"]');
    await page.click('#qiblaCameraBtn');
    await page.waitForFunction(() => document.getElementById('qiblaInfo').textContent.startsWith('من موقعك')); // London: 119 degrees
    await turn(360 - 119);
    assert.ok(await page.isVisible('#qiblaMark'));
    assert.match(await page.textContent('#qiblaTurn'), /أنت مواجه للقبلة/);
    await turn(0); // north: the qibla is to the right
    assert.ok(!(await page.isVisible('#qiblaMark')));
    assert.match(await page.textContent('#qiblaTurn'), /يمينًا 119°/);
  });
  await test('an angle that does not know north changes nothing', async () => {
    await turn(360 - 119, false);
    assert.match(await page.textContent('#qiblaTurn'), /يمينًا 119°/);
  });
  await test('the camera is switched off', async () => {
    await page.click('#qiblaCameraBtn');
    assert.strictEqual(await page.evaluate(() => document.getElementById('qiblaVideo').srcObject.active), false);
  });
  await test('zakat asks for the price of the day', async () => {
    await page.click('[data-tab="zakat"]');
    await page.fill('#zCash', '10000');
    await page.click('#zakatCalcBtn');
    assert.match(await page.textContent('#zakatResult'), /اكتب سعر/);
    await page.fill('#zGoldPrice', '100');
    await page.click('#zakatCalcBtn');
    assert.match(await page.textContent('#zakatResult'), /الزكاة المستحقة: 250/);
  });
  await test('no script error', () => assert.deepStrictEqual(errors, []));

  await browser.close();
  server.kill();
  console.log(`\nSummary: ${passed} Passed, ${failed} Failed`);
  process.exit(failed ? 1 : 0);
})();
