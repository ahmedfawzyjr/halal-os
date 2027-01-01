/** The accessibility settings change the page in a real browser. Needs Playwright's Chromium. */
const assert = require('assert');
const http = require('http');
const { spawn } = require('child_process');
const path = require('path');
const { chromium } = require('playwright');

const PORT = 3391;
let passed = 0, failed = 0;
async function test(name, fn) {
  try { await fn(); passed++; console.log(`  ✔ ${name}`); } catch (e) { failed++; console.error(`  ✖ ${name}: ${e.message}`); }
}
const up = () => new Promise((resolve) => { http.get(`http://127.0.0.1:${PORT}/`, (r) => { r.resume(); resolve(true); }).on('error', () => resolve(false)); });

(async () => {
  const server = spawn(process.execPath, [path.join(__dirname, '..', 'desktop-shell.js'), '--port', String(PORT)], { stdio: 'ignore' });
  for (let i = 0; i < 50 && !(await up()); i++) await new Promise((r) => setTimeout(r, 100));
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1280, height: 800 } });
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  const open = async () => {
    await page.route('https://**', (route) => route.abort());
    await page.goto(`http://127.0.0.1:${PORT}/`);
    await page.evaluate(() => {
      for (const id of ['boot-screen', 'setup-wizard']) document.getElementById(id).style.display = 'none';
      document.getElementById('desktop-shell').classList.add('active');
      openWindow('window-settings');
      selectSettingsSubTab('accessibility');
      window.spoken = [];
      speechSynthesis.speak = (u) => window.spoken.push(u.text);
    });
  };
  const choose = (id) => page.evaluate((i) => document.getElementById(i).click(), id);
  await open();

  await test('window contents grow, and stay so after a reload', async () => {
    const width = () => page.evaluate(() => document.getElementById('access-test').getBoundingClientRect().height);
    const before = await width();
    await page.evaluate(() => setAccess('zoom', 150));
    assert.ok(await width() > before * 1.4);
    await open();
    assert.ok(await width() > before * 1.4);
    await page.evaluate(() => setAccess('zoom', 100));
  });
  await test('colour correction keeps greys and separates red from green', async () => {
    const pixel = (kind, color) => page.evaluate(async ([k, c]) => {
      setAccess('colors', k);
      const canvas = new OffscreenCanvas(1, 1).getContext('2d');
      const probe = document.createElement('canvas'); probe.width = probe.height = 1;
      const g = probe.getContext('2d'); g.fillStyle = c; g.fillRect(0, 0, 1, 1);
      canvas.filter = 'none'; canvas.drawImage(probe, 0, 0);
      const [r, gr, b] = canvas.getImageData(0, 0, 1, 1).data;
      const m = document.getElementById('access-matrix').getAttribute('values').split(' ').map(Number);
      return [0, 1, 2].map((i) => Math.round(m[i * 5] * r + m[i * 5 + 1] * gr + m[i * 5 + 2] * b));
    }, [kind, color]);
    for (const kind of ['protanopia', 'deuteranopia', 'tritanopia']) {
      const grey = await pixel(kind, 'rgb(128,128,128)');
      assert.ok(grey.every((v) => Math.abs(v - 128) <= 1), `${kind}: ${grey}`);
    }
    const red = await pixel('deuteranopia', 'rgb(200,0,0)'), green = await pixel('deuteranopia', 'rgb(0,200,0)');
    assert.ok(Math.abs(red[2] - green[2]) > 60, `${red} / ${green}`);
    assert.match(await page.evaluate(() => getComputedStyle(document.getElementById('desktop-shell')).filter), /access-colors/);
    await page.evaluate(() => setAccess('colors', 'none'));
  });
  await test('the magnifier enlarges around the pointer', async () => {
    await page.keyboard.press('Control+Alt+m');
    await page.mouse.move(640, 400);
    assert.strictEqual(await page.evaluate(() => document.getElementById('desktop-shell').getBoundingClientRect().width), 2560);
    await page.keyboard.press('Control+Alt+m');
  });
  await test('read aloud names the focused control and new messages', async () => {
    await choose('access-reader');
    await page.focus('#access-contrast');
    await page.evaluate(() => showInsha('Salam', 'info'));
    await page.waitForTimeout(100);
    const said = (await page.evaluate(() => window.spoken)).join('|');
    assert.match(said, /High contrast, switch, off/); assert.match(said, /Salam/);
    await choose('access-reader');
  });
  await test('spoken words press what they name, in both languages', async () => {
    const say = (words) => page.evaluate((w) => voiceCommand(w), words);
    const open = (id) => page.evaluate((i) => document.getElementById(i).classList.contains('active'), id);
    assert.strictEqual(await say('Open file manager.'), true);
    assert.ok(await open('window-files'));
    assert.strictEqual(await say('أغلق النافذة'), true);
    assert.ok(!(await open('window-files')));
    assert.strictEqual(await say('What time is Fajr?'), false);
    await say('Show numbers.');
    const number = await page.evaluate(() => {
      const box = document.getElementById('access-contrast').getBoundingClientRect();
      return [...document.querySelectorAll('.access-number')].find((n) => Math.abs(parseFloat(n.style.left) - box.left) < 2 && Math.abs(parseFloat(n.style.top) - box.top) < 2)?.textContent;
    });
    const before = await page.isChecked('#access-contrast');
    await say(number.replace(/\d/g, (d) => '٠١٢٣٤٥٦٧٨٩'[d]));
    assert.strictEqual(await page.isChecked('#access-contrast'), !before);
    assert.strictEqual(await page.locator('.access-number').count(), 0);
    await page.evaluate(() => setAccess('contrast', false));
  });
  await test('resting the pointer clicks', async () => {
    await page.evaluate(() => setAccess('dwellSeconds', 0.5));
    await choose('access-dwell');
    const box = await page.locator('#qs-contrast').evaluate(() => { const r = document.getElementById('dock-window-files').getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; });
    await page.mouse.move(box[0], box[1] - 60); await page.mouse.move(...box);
    await page.waitForTimeout(900);
    assert.ok(await page.evaluate(() => document.getElementById('window-files').getClientRects().length));
    await choose('access-dwell');
    await page.evaluate(() => closeWindow('window-files'));
  });
  await test('one key reaches and opens a window', async () => {
    await page.evaluate(() => { document.activeElement.blur(); closeWindow('window-settings'); setAccess('scanSeconds', 0.5); setAccess('scanning', true); });
    for (const wanted of ['.amal-bar', '#dock-window-files']) {
      await page.waitForFunction((w) => document.querySelector('.access-scan')?.matches(w), wanted, { timeout: 15000 });
      await page.keyboard.press('Space');
    }
    await page.waitForFunction(() => document.getElementById('window-files').getClientRects().length > 0);
    await page.keyboard.press('Escape');
    assert.strictEqual(await page.evaluate(() => document.querySelectorAll('.access-scan').length), 0);
  });
  await test('do not disturb hides all but prayer notifications and lists them', async () => {
    await page.evaluate(() => { document.getElementById('notification-container').innerHTML = ''; setAccess('quiet', true); showInshaNotification('File Deleted', 'x'); showInshaNotification('Adhan Call Triggered', 'x'); });
    assert.deepStrictEqual(await page.locator('.toast-title').allTextContents(), ['Adhan Call Triggered']);
    assert.match(await page.evaluate(() => document.getElementById('notifications-panel').textContent), /File Deleted/);
  });
  await test('no script error', () => assert.deepStrictEqual(errors, []));

  if (process.argv[2]) { await page.evaluate(() => { setAccess('quiet', false); openWindow('window-settings'); selectSettingsSubTab('accessibility'); }); await page.waitForTimeout(6000); await page.screenshot({ path: process.argv[2] }); }
  await browser.close();
  server.kill();
  console.log(`\nSummary: ${passed} Passed, ${failed} Failed`);
  process.exit(failed ? 1 : 0);
})();
