/** The whole Quran and the hadith books can be read and searched in a real browser. */
const assert = require('assert');
const http = require('http');
const { spawn } = require('child_process');
const path = require('path');
const { chromium } = require('playwright');

const PORT = 3392;
let passed = 0, failed = 0;
async function test(name, fn) {
  try { await fn(); passed++; console.log(`  ✔ ${name}`); } catch (e) { failed++; console.error(`  ✖ ${name}: ${e.message}`); }
}
const up = () => new Promise((resolve) => { http.get(`http://127.0.0.1:${PORT}/`, (r) => { r.resume(); resolve(true); }).on('error', () => resolve(false)); });

(async () => {
  const server = spawn(process.execPath, [path.join(__dirname, '..', 'desktop-shell.js'), '--port', String(PORT)], { stdio: 'ignore' });
  for (let i = 0; i < 50 && !(await up()); i++) await new Promise((r) => setTimeout(r, 100));
  const browser = await chromium.launch();
  // A service worker would fetch the recitation past the route below
  const page = await browser.newPage({ viewport: { width: 1280, height: 800 }, serviceWorkers: 'block' });
  page.setDefaultTimeout(15000);
  await page.route('https://everyayah.com/**', (route) => route.abort());
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  const open = async () => {
    await page.goto(`http://127.0.0.1:${PORT}/`);
    await page.evaluate(() => {
      for (const id of ['boot-screen', 'setup-wizard']) document.getElementById(id).style.display = 'none';
      document.getElementById('desktop-shell').classList.add('active');
      openWindow('window-islamic'); maximizeWindow('window-islamic'); selectIslamicSubTab('quran');
    });
    await page.waitForSelector('#quran-verses-container article');
  };
  const list = '#quran-verses-container';
  const shot = async (name) => { if (process.argv[2]) await page.screenshot({ path: `${process.argv[2]}/${name}.png` }); };
  await open();

  await test('every surah can be chosen; the longest has all 286 verses', async () => {
    assert.strictEqual(await page.locator('#quran-surah-select option').count(), 114);
    await page.selectOption('#quran-surah-select', '2');
    await page.waitForSelector('#verse-card-2-286');
    assert.strictEqual(await page.locator(`${list} article`).count(), 286);
  });
  await test('tajweed marks leave the text unchanged', async () => {
    const [shown, source, marks] = await page.evaluate(async () => {
      const clean = (s) => s.replace(/\s*﴿.*$/, '');
      const shownText = [...document.querySelectorAll('#quran-verses-container .quran-verse-arabic')].map((e) => clean(e.textContent));
      return [shownText, (await (await fetch('islamic/data/quran/ar.json')).json()).surahs[1], document.querySelectorAll('#quran-verses-container [class^="tajweed-"]').length];
    });
    assert.deepStrictEqual(shown, source);
    assert.ok(marks > 1000, String(marks));
  });
  await test('the last surah is kept when the page opens again', async () => {
    await open();
    await page.waitForSelector('#verse-card-2-286');
    await page.waitForTimeout(700);
    assert.strictEqual(await page.locator(`${list} article`).count(), 286);
  });
  await test('the translation changes with its credit and is kept', async () => {
    await page.selectOption('#quran-translation-select', 'fr');
    await page.waitForFunction(() => /Hamidullah/.test(document.querySelector('.quran-credit')?.textContent));
    await open();
    await page.waitForSelector('.quran-verse-translation[lang="fr"]');
    await page.selectOption('#quran-translation-select', 'en');
    await page.waitForSelector('.quran-verse-translation[lang="en"]');
  });
  await test('tafsir appears for the surah', async () => {
    await page.evaluate(() => toggleQuranTafsir());
    await page.waitForSelector('.quran-verse-tafsir');
    await shot('quran');
    await page.evaluate(() => toggleQuranTafsir());
  });
  await test('search works without vowel signs, in a translation and by number', async () => {
    const search = async (q) => { await page.fill('#quran-local-search', q); await page.waitForFunction((w) => quranPlayerState.searchFilter === w && document.querySelector('.quran-result, #quran-verses-container > p.quran-credit:only-child'), q); await page.waitForTimeout(500); return page.locator('.quran-result .tag').allTextContents(); };
    assert.ok((await search('الله لا اله الا هو الحي القيوم')).some((t) => t.endsWith('2:255')));
    assert.ok((await search('the alchemy')).length === 0);
    assert.deepStrictEqual(await search('112:1'), ['Al-Ikhlas 112:1']);
    await shot('quran-search');
    await page.click('.quran-result');
    await page.waitForSelector('#verse-card-112-1');
  });
  await test('a page number opens its first verse', async () => {
    await page.evaluate(() => goToQuranPart('page', 604));
    await page.waitForSelector('#verse-card-112-1');
    await page.evaluate(() => goToQuranPart('juz', 30));
    await page.waitForSelector('#verse-card-78-1');
  });
  await test('without a stored recitation nothing is played and the person is told', async () => {
    await page.evaluate(() => playAyahAudio(0));
    await page.waitForFunction(() => /not stored/.test(document.getElementById('notification-container').textContent));
    assert.strictEqual(await page.evaluate(() => quranPlayerState.isPlaying), false);
  });
  await test('hadith books open by chapter, number and word', async () => {
    await page.evaluate(() => selectIslamicSubTab('hadith'));
    await page.waitForSelector('#hadith-list article');
    assert.match(await page.locator('#hadith-list article').first().textContent(), /صحيح البخاري 1\D/);
    await page.evaluate(() => setHadithView('query', 'انما الاعمال بالنيات'));
    await page.waitForFunction(() => /found/.test(document.getElementById('hadith-list').textContent));
    await shot('hadith');
    assert.ok(await page.locator('#hadith-list article').count() > 0);
    await page.evaluate(() => { setHadithView('query', 'الدين النصيحة'); setHadithView('book', 'muslim'); });
    await page.waitForFunction(() => /صحيح مسلم/.test(document.getElementById('hadith-list').textContent));
  });
  await test('the browser page searches both', async () => {
    await page.evaluate(() => { openWindow('window-browser'); document.getElementById('browser-search-input').value = 'الصبر'; return searchBrowserQuran(); });
    const text = await page.textContent('#browser-quran-result-pane');
    assert.match(text, /\d+ verses/); assert.match(text, /Sahih Muslim: [1-9]/);
  });
  await test('the daily verse is the same all day and differs the next', async () => {
    const verse = (d) => page.evaluate(async (x) => { await showDailyVerse(new Date(x)); return document.getElementById('ilm-daily-verse').textContent; }, d);
    const a = await verse('2027-01-01T01:00Z');
    assert.strictEqual(a, await verse('2027-01-01T23:00Z')); assert.notStrictEqual(a, await verse('2027-01-02T01:00Z'));
  });
  await test('windows cover the desktop widgets', async () => {
    const top = await page.evaluate(() => {
      openWindow('window-islamic'); maximizeWindow('window-islamic'); // back to its own size
      maximizeWindow('window-islamic');
      const box = document.getElementById('widget-prayer-times').getBoundingClientRect();
      return !!document.elementFromPoint(box.x + box.width / 2, box.y + 60)?.closest('.os-window');
    });
    assert.ok(top);
  });
  await test('no script error', () => assert.deepStrictEqual(errors, []));

  await browser.close();
  server.kill();
  console.log(`\nSummary: ${passed} Passed, ${failed} Failed`);
  process.exit(failed ? 1 : 0);
})();
