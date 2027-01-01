/** Amina and "My worship" against the real AI service; only the language model and the speech engine are stand-ins. */
const assert = require('assert');
const fs = require('fs');
const http = require('http');
const os = require('os');
const path = require('path');
const { spawn, execFileSync } = require('child_process');
const { chromium } = require('playwright');

const ROOT = path.join(__dirname, '..');
const SHELL = 3395, AI = 8496, OLLAMA = 8497, FEED = 8498, SAFA = 8499;
const work = fs.mkdtempSync(path.join(os.tmpdir(), 'halal-amina-'));
const children = [];
const run = (command, args, env = {}) => children.push(spawn(command, args, { stdio: 'ignore', cwd: ROOT, env: { ...process.env, ...env } }));
const answers = (url) => new Promise((resolve) => { http.get(url, (r) => { r.resume(); resolve(true); }).on('error', () => resolve(false)); });
async function until(check, what, seconds = 20) {
  for (let i = 0; i < seconds * 10; i++) { if (await check()) return; await new Promise((r) => setTimeout(r, 100)); }
  throw new Error(`waited too long for ${what}`);
}
let passed = 0, failed = 0, shot;
async function test(name, fn) {
  try { await fn(); passed++; console.log(`  ✔ ${name}`); } catch (e) { failed++; console.error(`  ✖ ${name}: ${e.message}`); if (shot) await shot('failed'); }
}

/** Speaks Ollama's protocol: one model can be downloaded, and answers what it was asked. */
const models = [];
const ollama = http.createServer((req, res) => {
  let body = '';
  req.on('data', (d) => { body += d; });
  req.on('end', () => {
    const data = body ? JSON.parse(body) : {};
    const lines = (...rows) => res.end(rows.map((r) => JSON.stringify(r) + '\n').join(''));
    if (req.url === '/api/version') lines({ version: '0.9.9' });
    else if (req.url === '/api/tags') lines({ models });
    else if (req.url === '/api/ps') lines({ models: [] });
    else if (req.url === '/api/show') lines({ capabilities: ['completion'] });
    else if (req.url === '/api/pull') { models.push({ name: data.model ?? data.name, size: 1000, details: { family: 'qwen2' } }); lines({ status: 'pulling', digest: 'x', total: 10, completed: 10 }, { status: 'success' }); }
    else if (req.url === '/api/chat') {
      const last = data.messages.at(-1).content, reply = `<img src=x onerror="window.hacked=1"> heard ${data.messages.length} ${last.slice(-20)}`;
      if (data.stream) lines({ message: { content: reply.slice(0, 20) } }, { message: { content: reply.slice(20) } }, { done: true }); else lines({ message: { content: reply } });
    } else { res.statusCode = 404; lines({ error: 'no' }); }
  });
});

(async () => {
  await new Promise((r) => { ollama.listen(OLLAMA, '127.0.0.1', r); });
  run('python3', ['ai/local_engine.py', '--serve', '--port', String(AI)], { HALAL_AI_DB_PATH: path.join(work, 'ai.db'), HALAL_OLLAMA_URL: `http://127.0.0.1:${OLLAMA}`, HALAL_ACTIONS: 'session' });
  execFileSync('cargo', ['build', '--quiet'], { cwd: path.join(ROOT, 'browser'), stdio: 'inherit' });
  run('browser/target/debug/safa-browser', ['--proxy', '--listen', `127.0.0.1:${SAFA}`, '--settings', path.join(work, 'safa.json'), '--lists', 'browser/lists'], { HALAL_ALLOWED_ORIGINS: `http://127.0.0.1:${SHELL}` });
  run(process.execPath, ['desktop-shell.js', '--port', String(SHELL)]);
  await until(() => answers(`http://127.0.0.1:${AI}/health`), 'the AI service');
  await until(() => answers(`http://127.0.0.1:${SHELL}/`), 'the shell');
  const browser = await chromium.launch({ args: ['--use-fake-device-for-media-stream', '--use-fake-ui-for-media-stream', '--autoplay-policy=no-user-gesture-required'] });
  const page = await browser.newPage({ viewport: { width: 1280, height: 800 }, serviceWorkers: 'block' });
  page.setDefaultTimeout(15000);
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  await page.route('http://127.0.0.1:8088/**', async (route) => {
    const url = route.request().url().replace(':8088', `:${AI}`);
    if (url.endsWith('/voice/transcribe')) { heard = route.request().postDataJSON().audio; await route.fulfill({ json: { text: 'hadith of the day', engine: 'stand-in' }, headers: { 'Access-Control-Allow-Origin': '*' } }); return; }
    await route.fulfill({ response: await route.fetch({ url }) });
  });
  await page.route('http://127.0.0.1:8888/**', async (route) => route.fulfill({ response: await route.fetch({ url: route.request().url().replace(':8888', `:${SAFA}`) }) }));
  let heard = '';
  await page.goto(`http://127.0.0.1:${SHELL}/`);
  await page.evaluate(() => {
    for (const id of ['boot-screen', 'setup-wizard']) document.getElementById(id).style.display = 'none';
    document.getElementById('desktop-shell').classList.add('active');
    openWindow('window-amina'); maximizeWindow('window-amina');
  });
  shot = async (name) => { if (process.argv[2]) await page.screenshot({ path: `${process.argv[2]}/amina-${name}.png` }); };
  const last = page.locator('#amina-chat-history .amina-bubble.assistant').last();
  const say = async (text) => {
    const count = await page.locator('#amina-chat-history .amina-bubble.assistant').count();
    await page.fill('#amina-text-input', text);
    await page.press('#amina-text-input', 'Enter');
    await page.waitForFunction((n) => { const all = document.querySelectorAll('#amina-chat-history .amina-bubble.assistant'); return all.length > n && !all[all.length - 1].querySelector('.typing-indicator') && (all[all.length - 1].querySelector('.amina-bubble-actions') || all[all.length - 1].matches('.failed')); }, count);
    return last.locator('.amina-words').innerText();
  };
  const submit = async (root, form, values = {}) => {
    for (const [k, v] of Object.entries(values)) {
      const field = page.locator(`${root} [data-form="${form}"] [name="${k}"]`);
      if (await field.evaluate((e) => e.tagName) === 'SELECT') await field.selectOption(String(v)); else await field.fill(String(v));
    }
    await page.click(`${root} [data-form="${form}"] button:not([type])`);
  };
  const shows = (selector, text) => page.waitForFunction(([s, t]) => document.querySelector(s)?.innerText.includes(t), [selector, text]);

  await test('a prayer time comes from the service, not from the page', async () => {
    assert.match(await say('What time is Fajr?'), /\d{1,2}:\d{2}/);
    await shot('chat');
  });
  await test('what a person types is shown as text, never run', async () => {
    await say('<img src=x onerror="window.hacked=1">');
    assert.strictEqual(await page.evaluate(() => window.hacked), undefined);
    assert.match(await page.locator('.amina-bubble.user').last().innerText(), /<img src=x/);
  });
  await test('a spoken action is carried out through the settings app', async () => {
    await page.evaluate(() => { window.opened = []; nativeSettings.available = true; HTMLAnchorElement.prototype.click = function () { window.opened.push(this.href); }; });
    await say('set the volume to 40');
    assert.deepStrictEqual(await page.evaluate(() => window.opened), ['halal-settings:do/volume_set/40']);
  });
  await test('without a model, sources are shown and nothing is invented', async () => {
    await page.selectOption('#amina-mode', 'ask');
    await say('patience');
    assert.ok(await last.locator('details p').count() > 0);
    await page.selectOption('#amina-mode', 'chat');
    assert.match(await say('Who are you?'), /No language model is installed/);
  });
  await test('a model is downloaded, used and deleted', async () => {
    await page.click('#amina-nav [data-view="models"]');
    await shot('models');
    await page.click('#amina-main [data-act="pull"][data-name="qwen2.5:1.5b"]');
    await page.waitForSelector('#amina-main [data-act="delete"][data-name="qwen2.5:1.5b"]');
    await page.click('#amina-nav [data-view="chat"]');
    const first = await say('first question');
    assert.match(first, /heard 2 .*first question/);
    assert.match(await say('second question'), /heard 4 .*second question/);
    assert.strictEqual(await page.evaluate(() => window.hacked), undefined);
  });
  await test('the microphone sends 16 kHz mono sound and the words are answered', async () => {
    await page.selectOption('#amina-mode', 'do');
    await page.click('#amina-mic');
    await page.waitForTimeout(900);
    await page.click('#amina-mic');
    await page.waitForFunction(() => [...document.querySelectorAll('.amina-bubble.user')].at(-1).innerText.includes('hadith of the day'));
    const wav = Buffer.from(heard, 'base64');
    assert.strictEqual(wav.toString('latin1', 0, 4), 'RIFF');
    assert.strictEqual(wav.readUInt32LE(24), 16000);
    assert.ok(wav.length > 16000, String(wav.length));
  });
  await test('text tools, weather switch and voice settings are kept', async () => {
    await page.click('#amina-nav [data-view="text"]');
    await submit('#amina-main', 'task', { input: 'zakat and prayer' });
    await shows('#amina-output', 'heard');
    await page.click('#amina-nav [data-view="home"]');
    await submit('#amina-main', 'feeds', { lat: 30.04, lon: 31.24, feeds: `http://127.0.0.1:${FEED}/rss` });
    await until(() => page.evaluate(async () => (await aiApi('GET', '/feeds/settings')).weather.lat === 30.04), 'the settings');
    await shot('home');
    await page.click('#amina-nav [data-view="voice"]');
    await submit('#amina-main', 'voice', { rate: 140 });
    await until(() => page.evaluate(async () => (await aiApi('GET', '/voice/settings')).settings.rate === 140), 'the voice');
  });

  await page.evaluate(() => { openWindow('window-islamic'); maximizeWindow('window-islamic'); selectIslamicSubTab('study'); });
  const main = '#study-main', view = (name) => page.click(`#study-nav [data-view="${name}"]`);
  await test('a reading plan counts the days that were read', async () => {
    await submit(main, 'plan', { name: 'Ramadan', days: 30 });
    await shows(main, '1/30');
    await page.click(`${main} [data-act="done"]`);
    await shows(main, '2/30');
    await shot('plans');
  });
  await test('verses to memorize come back when due', async () => {
    await view('memorize');
    await submit(main, 'memorize', { surah: 112, first: 1, last: 4 });
    await page.waitForSelector(`${main} .study-verse`);
    assert.strictEqual(await page.locator(`${main} .study-verse`).count(), 4);
    await shot('memorize');
    await page.click(`${main} [data-act="review"][data-quality="5"]`);
    await page.waitForFunction(() => document.querySelectorAll('#study-main .study-verse').length === 3);
  });
  await test('prayers are written down and counted', async () => {
    await view('prayers');
    await page.click(`${main} [data-act="pray"][data-prayer="Fajr"][data-together]`);
    await shows(main, 'in congregation 1');
    await shot('prayers');
  });
  await test('zakat is counted from real entries and never from a guessed price', async () => {
    await view('zakat');
    await submit(main, 'asset', { kind: 'cash', amount: 100000 });
    await shows(main, '100,000 EGP');
    await shows(main, 'no price is guessed');
    await submit(main, 'price', { price_per_gram: 100 });
    await shows(main, 'Zakat due: \u20682,500');
    await submit(main, 'payment', { amount: 500, recipient: 'A family' });
    await shows(main, '2,000');
    await shot('zakat');
  });
  await test('reminders, charities and saved hadith', async () => {
    await view('reminders');
    await submit(main, 'reminders', { before_minutes: 10, iqama_Fajr: 25 });
    await until(() => page.evaluate(async () => { const s = await aiApi('GET', '/reminders/settings'); return s.before_minutes === 10 && s.iqama_minutes.Fajr === 25; }), 'the reminders');
    await view('charities');
    await shows(main, 'recommends no charity');
    await page.setInputFiles(`${main} [name="file"]`, { name: 'list.csv', mimeType: 'text/csv', buffer: Buffer.from('name,city,accepts_zakat\nFood Bank,Cairo,yes\n') });
    await submit(main, 'import', { source: 'my own list' });
    await shows(main, 'Food Bank');
    await view('hadith');
    await page.click(`${main} [data-act="mark"]`);
    await page.waitForSelector(`${main} [data-act="unmark"]`);
  });
  await test('everything also reads in Arabic', async () => {
    await page.evaluate(() => changeSystemLanguage('ar'));
    await view('plans');
    await shows(main, 'خطة جديدة');
    await shot('arabic');
  });
  await test('the browser window asks the real filter before it opens a page', async () => {
    await page.evaluate(() => { changeSystemLanguage('en'); openWindow('window-browser'); maximizeWindow('window-browser'); return renderSafa(); });
    await shows('#safa-main', 'domains are refused');
    await submit('#safa-main', 'go', { address: 'www.bet365.com' });
    await shows('#safa-refused', 'Refused');
    await shot('safa');
    const [tab] = await Promise.all([page.context().waitForEvent('page'), submit('#safa-main', 'go', { address: `http://127.0.0.1:${SHELL}/favicon.svg` })]);
    await tab.waitForURL(/favicon/);
    await tab.close();
  });
  await test('parental control is set with a PIN and cannot be lifted without it', async () => {
    await submit('#safa-main', 'parental', { pin: '482913', level: 'strict', daily_limit_minutes: 90 });
    await shows('#safa-main', 'Parental control is on');
    await submit('#safa-main', 'parental', { pin: '000000', daily_limit_minutes: 900 });
    await shows('body', 'Wrong PIN');
    await page.evaluate(() => renderSafa());
    assert.strictEqual(await page.inputValue('#safa-main [name="daily_limit_minutes"]'), '90');
  });
  await test('an app leaves the dock and comes back', async () => {
    await page.evaluate(() => closeWindow('window-store'));
    const item = page.locator('#dock-window-store');
    await item.click({ button: 'right' });
    await page.click('#dcm-pin');
    await item.waitFor({ state: 'hidden' });
    await page.evaluate(() => openWindow('window-store'));
    await item.waitFor();
    await item.click({ button: 'right' });
    await page.click('#dcm-pin');
    await page.evaluate(() => closeWindow('window-store'));
    await item.waitFor();
    await page.evaluate(() => { window.opened = []; nativeSettings.available = true; HTMLAnchorElement.prototype.click = function () { window.opened.push(this.href); }; launchApp('terminal'); });
    assert.deepStrictEqual(await page.evaluate(() => window.opened), ['halal-settings:terminal']);
  });
  await test('no error in the page', () => assert.deepStrictEqual(errors, []));

  await browser.close();
  children.forEach((c) => c.kill());
  ollama.close();
  fs.rmSync(work, { recursive: true, force: true });
  console.log(`\nSummary: ${passed} Passed, ${failed} Failed`);
  process.exit(failed ? 1 : 0);
})().catch((e) => { console.error(e); children.forEach((c) => c.kill()); process.exit(1); });
