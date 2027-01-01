/** The Safa extension in a real Chromium with the real filtering proxy, AI engine and cloud. */
const assert = require('assert');
const fs = require('fs');
const http = require('http');
const os = require('os');
const path = require('path');
const { spawn, execFileSync } = require('child_process');
const { chromium } = require('playwright');

const ROOT = path.join(__dirname, '..');
// Chromium names an unpacked extension after its folder
const ID = [...require('crypto').createHash('sha256').update(path.join(ROOT, 'browser', 'extension')).digest('hex').slice(0, 32)].map((c) => String.fromCharCode(97 + parseInt(c, 16))).join('');
const work = fs.mkdtempSync(path.join(os.tmpdir(), 'safa-'));
const children = [];
const run = (command, args, env = {}) => children.push(spawn(command, args, { stdio: 'ignore', cwd: ROOT, env: { ...process.env, HALAL_ALLOWED_ORIGINS: `chrome-extension://${ID}`, ...env } }));
const answers = (url) => new Promise((resolve) => { http.get(url, (r) => { r.resume(); resolve(true); }).on('error', () => resolve(false)); });
async function until(check, what, seconds = 15) {
  for (let i = 0; i < seconds * 10; i++) { const value = await check(); if (value) return value; await new Promise((r) => setTimeout(r, 100)); }
  throw new Error(`waited too long for ${what}`);
}
let passed = 0, failed = 0;
async function test(name, fn) {
  try { await fn(); passed++; console.log(`  ✔ ${name}`); } catch (e) { failed++; console.error(`  ✖ ${name}: ${e.message}`); }
}

const PAGE = `<!DOCTYPE html><title>On patience</title><nav>${'<a href="/x">Menu entry of the site with a long label</a>'.repeat(5)}</nav>
<div id="story"><h1>On patience</h1><p>${'Patience is light, and the reader shows this text alone. '.repeat(6)}</p><p onclick="window.hacked=1">${'A second paragraph follows the first one here. '.repeat(5)}</p></div><footer>Advertisement</footer>`;

async function open(profile) {
  const extension = path.join(ROOT, 'browser', 'extension');
  const context = await chromium.launchPersistentContext(path.join(work, profile), {
    channel: 'chromium', args: [`--disable-extensions-except=${extension}`, `--load-extension=${extension}`, '--host-resolver-rules=MAP site.test 127.0.0.1:3399', '--proxy-server=127.0.0.1:8888', '--proxy-bypass-list=127.0.0.1;localhost;site.test'],
  });
  const worker = context.serviceWorkers()[0] || await context.waitForEvent('serviceworker');
  return { context, worker };
}

(async () => {
  execFileSync('cargo', ['build', '--release', '--quiet'], { cwd: path.join(ROOT, 'browser'), stdio: 'inherit' });
  execFileSync('go', ['build', '-o', path.join(work, 'cloud'), '.'], { cwd: path.join(ROOT, 'cloud'), stdio: 'inherit' });
  run(path.join(ROOT, 'browser/target/release/safa-browser'), ['--proxy', '--listen', '127.0.0.1:8888', '--settings', path.join(work, 'safa.json')]);
  run('python3', ['ai/local_engine.py', '--serve', '--port', '8088'], { HALAL_AI_DB_PATH: path.join(work, 'ai.db') });
  run(path.join(work, 'cloud'), [], { PORT: '8082', HALAL_CLOUD_DATA_DIR: path.join(work, 'cloud-data') });
  run(process.execPath, ['desktop-shell.js', '--port', '3000']);
  const site = http.createServer((req, res) => {
    const feed = req.url === '/feed.xml';
    res.writeHead(200, { 'Content-Type': feed ? 'application/rss+xml' : 'text/html; charset=utf-8' });
    res.end(feed ? '<rss version="2.0"><channel><title>Town news</title><item><title>A new library opens</title><link>https://news.example/1</link></item></channel></rss>' : PAGE);
  }).listen(3399, '127.0.0.1');
  let first, second;
  try {
    for (const port of [8888, 8088, 8082, 3000]) await until(() => answers(`http://127.0.0.1:${port}/`), `port ${port}`, 30);
    first = await open('one');
    const { context, worker } = first;
    const page = await context.newPage();

    await test('the extension starts', () => assert.strictEqual(new URL(worker.url()).host, ID));
    await test('reader view shows only the article, without its scripts', async () => {
      await page.goto('http://site.test/');
      await page.bringToFront();
      await worker.evaluate(() => openReader());
      const text = await page.evaluate(() => document.getElementById('safa-reader').shadowRoot.querySelector('article').textContent);
      assert.match(text, /Patience is light/); assert.match(text, /second paragraph/);
      assert.doesNotMatch(text, /Menu entry|Advertisement/);
      await page.evaluate(() => document.getElementById('safa-reader').shadowRoot.querySelector('article p[onclick]')).then((e) => assert.ok(!e));
      await worker.evaluate(() => openReader());
      assert.strictEqual(await page.locator('#safa-reader').count(), 0);
    });
    await test('the next prayer is known and a banner opens when its time comes', async () => {
      await worker.evaluate(() => checkPrayers(new Date()));
      const next = await worker.evaluate(async () => (await chrome.storage.local.get('next')).next);
      assert.strictEqual(next.kind, 'adhan');
      await worker.evaluate((due) => checkPrayers(new Date(new Date(due).getTime() - 20 * 60000)), next.due_at);
      await worker.evaluate((due) => checkPrayers(new Date(new Date(due).getTime() + 30000)), next.due_at);
      assert.strictEqual(await page.evaluate(() => document.querySelector('#safa-prayer-banner').shadowRoot.querySelector('strong').textContent), next.title);
    });
    await test('screen time is counted, and the limit holds until the PIN is given', async () => {
      const set = (body) => page.request.post('http://127.0.0.1:8888/safa/parental', { data: body });
      await set({ pin: '4829', daily_limit_minutes: 2 });
      await worker.evaluate(async (url) => { // headless windows never have the focus that countMinute asks for
        chrome.windows.getLastFocused = async () => ({ focused: true, tabs: (await chrome.tabs.query({})).filter((t) => t.url === url).map((t) => ({ ...t, active: true })) });
        chrome.idle.queryState = async () => 'active';
        await countMinute(new Date());
      }, page.url());
      assert.deepStrictEqual(await worker.evaluate(() => screenTime()), { sites: { 'site.test': 1 }, total: 1 });
      await worker.evaluate(() => countMinute(new Date()));
      await page.waitForURL(/blocked\.html/);
      await page.goto('http://site.test/').catch(() => {});
      await page.waitForURL(/blocked\.html/);
      await page.fill('input[name=pin]', '0000'); await page.click('button');
      await page.waitForFunction(() => /Wrong PIN/.test(document.getElementById('message').textContent));
      await page.fill('input[name=pin]', '4829'); await page.click('button');
      await page.waitForURL('http://site.test/');
      await set({ pin: '4829', remove: true });
    });
    await test('a refused https site is explained', async () => {
      await page.goto('https://online-casino.test/').catch(() => {});
      await page.waitForURL(/blocked\.html/);
      assert.match(await page.textContent('#why'), /gambling/i);
    });
    await test('the popup shows today and refuses Tor while it is not running', async () => {
      const popup = await context.newPage();
      await popup.goto(`chrome-extension://${ID}/popup.html`);
      await popup.waitForFunction(() => /2 min/.test(document.getElementById('total').textContent));
      await popup.check('#tor').catch(() => {}); // it jumps back
      await popup.waitForFunction(() => /not running/.test(document.getElementById('message').textContent) && !document.getElementById('tor').checked);
      await popup.close();
    });
    await test('bookmarks reach a second browser; changes and deletions come back', async () => {
      const account = { username: 'aisha', password: 'Bismillah-2027!' };
      const made = await page.request.post('http://127.0.0.1:8082/api/v1/auth/register', { data: account });
      assert.ok(made.ok(), await made.text());
      const login = (b) => b.worker.evaluate((a) => cloudSignIn({ server: 'http://127.0.0.1:8082', ...a }), account);
      const sync = (b) => b.worker.evaluate(() => syncBookmarks(true));
      const all = (b) => b.worker.evaluate(async () => [...(await localBookmarks()).values()].map((m) => `${m.folder}|${m.title}|${m.url}`).sort());
      second = await open('two');
      await worker.evaluate(async () => {
        const folder = await chrome.bookmarks.create({ parentId: '1', title: 'Quran/Tafsir' });
        await chrome.bookmarks.create({ parentId: folder.id, title: 'Quran', url: 'https://quran.com/' });
        await chrome.bookmarks.create({ parentId: '1', title: 'Old', url: 'https://old.example/' });
      });
      await login(first); await sync(first); await login(second); await sync(second);
      assert.deepStrictEqual(await all(second), ['bar/Quran%2FTafsir|Quran|https://quran.com/', 'bar|Old|https://old.example/']);
      await second.worker.evaluate(async () => {
        const [quran] = await chrome.bookmarks.search({ url: 'https://quran.com/' });
        await chrome.bookmarks.update(quran.id, { title: 'The Quran' });
        const [old] = await chrome.bookmarks.search({ url: 'https://old.example/' });
        await chrome.bookmarks.remove(old.id);
      });
      await sync(second); await sync(first);
      assert.deepStrictEqual(await all(first), ['bar/Quran%2FTafsir|The Quran|https://quran.com/']);
      await sync(first); await sync(second); // nothing left to do, nothing doubled
      assert.deepStrictEqual(await all(second), await all(first));
    });
    await test('the start page searches the Quran and hadith', async () => {
      await page.goto('http://127.0.0.1:3000/start.html?q=%D8%A7%D9%84%D8%B5%D8%A8%D8%B1');
      await page.waitForFunction(() => /Quran: \d+/.test(document.getElementById('results').textContent));
      assert.ok(await page.locator('#results article').count() > 10);
      assert.match(await page.textContent('#next'), /\d\d:\d\d/);
      assert.match(await page.textContent('#news'), /No news source/);
      if (process.argv[2]) await page.screenshot({ path: `${process.argv[2]}/start.png` });
    });
  } finally {
    await first?.context.close(); await second?.context.close();
    site.close(); site.closeAllConnections?.();
    for (const child of children) child.kill();
    fs.rmSync(work, { recursive: true, force: true });
  }
  console.log(`\nSummary: ${passed} Passed, ${failed} Failed`);
  process.exit(failed ? 1 : 0);
})().catch((e) => { console.error(e); for (const child of children) child.kill(); process.exit(1); });
