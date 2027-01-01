/** The Files window against the real cloud service: two people in two browsers, and the command-line client. */
const assert = require('assert');
const fs = require('fs');
const http = require('http');
const os = require('os');
const path = require('path');
const { spawn, execFileSync } = require('child_process');
const { chromium } = require('playwright');

const ROOT = path.join(__dirname, '..');
const SHELL = 3394, CLOUD = 8393, SERVER = `http://127.0.0.1:${CLOUD}`;
const work = fs.mkdtempSync(path.join(os.tmpdir(), 'halal-cloud-'));
const children = [];
const run = (command, args, env = {}) => children.push(spawn(command, args, { stdio: 'ignore', cwd: ROOT, env: { ...process.env, ...env } }));
const answers = (url) => new Promise((resolve) => { http.get(url, (r) => { r.resume(); resolve(true); }).on('error', () => resolve(false)); });
async function until(check, what, seconds = 20) {
  for (let i = 0; i < seconds * 10; i++) { const value = await check(); if (value) return value; await new Promise((r) => setTimeout(r, 100)); }
  throw new Error(`waited too long for ${what}`);
}
let passed = 0, failed = 0;
async function test(name, fn) {
  try { await fn(); passed++; console.log(`  ✔ ${name}`); } catch (e) { failed++; console.error(`  ✖ ${name}: ${e.message}`); }
}
/** A PDF of one empty page. */
const PDF = '%PDF-1.1\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj\n3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 200 200]>>endobj\ntrailer<</Root 1 0 R>>\n';

(async () => {
  execFileSync('go', ['build', '-o', work, '.', './cmd/halal-sync'], { cwd: path.join(ROOT, 'cloud'), stdio: 'inherit' });
  const service = fs.readdirSync(work).find((f) => !f.startsWith('halal-sync'));
  run(path.join(work, service), [], { PORT: String(CLOUD), HALAL_CLOUD_DATA_DIR: path.join(work, 'data') });
  run(process.execPath, ['desktop-shell.js', '--port', String(SHELL)]);
  await until(() => answers(`${SERVER}/health`), 'the cloud');
  await until(() => answers(`http://127.0.0.1:${SHELL}/`), 'the shell');
  const browser = await chromium.launch({ args: ['--use-fake-device-for-media-stream', '--use-fake-ui-for-media-stream', '--auto-select-desktop-capture-source=Entire screen'] });
  const errors = [];
  const main = '#cloud-main';
  async function person(name) {
    const context = await browser.newContext({ viewport: { width: 1280, height: 800 }, serviceWorkers: 'block', acceptDownloads: true });
    const page = await context.newPage();
    page.setDefaultTimeout(15000);
    page.on('pageerror', (e) => errors.push(`${name}: ${e.message}`));
    await show(page);
    return page;
  }
  async function show(page) {
    await page.goto(`http://127.0.0.1:${SHELL}/`);
    await page.evaluate(() => {
      for (const id of ['boot-screen', 'setup-wizard']) document.getElementById(id).style.display = 'none';
      document.getElementById('desktop-shell').classList.add('active');
      openWindow('window-files'); maximizeWindow('window-files');
    });
  }
  async function enter(page, name, button) {
    await page.fill(`${main} [name="username"]`, name);
    await page.fill(`${main} [name="password"]`, `a long password of ${name}`);
    await page.fill(`${main} [name="server"]`, SERVER);
    await page.click(`${main} button[value="${button}"]`);
    await page.waitForSelector(`${main} [data-drop]`);
  }
  const view = async (page, name) => { await page.click(`#cloud-nav [data-view="${name}"]`); await page.waitForFunction(() => !/^(Loading|جارٍ)/.test(document.querySelector('#cloud-main').textContent)); };
  const dialog = async (page, values = {}) => {
    await page.waitForSelector('.cloud-dialog');
    for (const [k, v] of Object.entries(values)) await page.fill(`.cloud-dialog [name="${k}"]`, v);
    await page.click('.cloud-dialog button[value="ok"]');
  };
  const shot = async (page, name) => { if (process.argv[2]) await page.screenshot({ path: `${process.argv[2]}/cloud-${name}.png` }); };
  const aisha = await person('aisha'), bilal = await person('bilal');

  await test('two people make accounts on the server they chose', async () => {
    await shot(aisha, 'signin');
    await enter(aisha, 'aisha', 'register');
    await enter(bilal, 'bilal', 'register');
  });
  await test('a password is never sent in the open to another computer', async () => {
    const other = await person('other');
    await other.fill(`${main} [name="username"]`, 'x');
    await other.fill(`${main} [name="password"]`, 'password');
    await other.fill(`${main} [name="server"]`, 'http://cloud.example');
    await other.click(`${main} button[value="login"]`);
    await other.getByText('Use an https address').first().waitFor();
    await other.context().close();
  });
  await test('files are uploaded, found, shown and kept in folders', async () => {
    await aisha.setInputFiles(`${main} [data-input="upload"]`, [{ name: 'notes.txt', mimeType: 'text/plain', buffer: Buffer.from('<b>Patience</b> is light') }, { name: 'page.pdf', mimeType: 'application/pdf', buffer: Buffer.from(PDF) }]);
    await aisha.waitForSelector(`${main} [data-file="page.pdf"]`);
    await aisha.click(`${main} [data-file="notes.txt"] [data-act="open"]`);
    assert.strictEqual(await aisha.textContent(`${main} pre`), '<b>Patience</b> is light');
    await aisha.click(`${main} [data-act="reload"]`);
    await aisha.click(`${main} [data-file="page.pdf"] [data-act="open"]`);
    assert.match(await aisha.getAttribute(`${main} iframe`, 'src'), /^blob:/);
    await aisha.click(`${main} [data-act="reload"]`);
    await aisha.click(`${main} [data-file="notes.txt"] [data-act="rename"]`);
    await dialog(aisha, { path: 'Study/notes.txt' });
    await aisha.click(`${main} [data-act="folder"][data-folder="Study/"]`);
    await aisha.waitForSelector(`${main} [data-file="Study/notes.txt"]`);
    await aisha.click(`${main} .cloud-crumb`);
    await aisha.fill(`${main} [data-input="search"]`, 'NOTES');
    await aisha.waitForSelector(`${main} [data-file="Study/notes.txt"]`);
    await shot(aisha, 'files');
    await aisha.fill(`${main} [data-input="search"]`, '');
  });
  await test('a file is shared with a person, and with a link that has a password', async () => {
    await aisha.click(`${main} [data-file="page.pdf"] [data-act="share"]`);
    await dialog(aisha, { username: 'bilal' });
    await until(async () => { await view(bilal, 'shared'); return bilal.locator(`${main} [data-file="page.pdf"]`).count(); }, 'the shared file');
    assert.strictEqual(await bilal.locator(`${main} [data-act="delete"]`).count(), 0);
    await aisha.click(`${main} [data-file="page.pdf"] [data-act="share"]`);
    await dialog(aisha, { password: 'open sesame' });
    const link = await aisha.inputValue('.cloud-dialog [name="link"]');
    await dialog(aisha);
    assert.strictEqual((await fetch(link)).status, 401);
    assert.strictEqual(await (await fetch(link, { headers: { 'X-Share-Password': 'open sesame' } })).text(), PDF);
  });
  await test('two people write one document at the same time and no word is lost', async () => {
    await view(aisha, 'documents');
    await aisha.click(`${main} [data-act="doc-new"]`);
    const text = '#cloud-doc-text';
    await aisha.fill(text, 'first line\n\nlast line');
    await aisha.getByText('Saved', { exact: true }).first().waitFor();
    await aisha.click(`${main} [data-act="doc-close"]`);
    await aisha.click(`${main} [data-act="doc-share"]`);
    await aisha.check('.cloud-dialog [name="write"]');
    await dialog(aisha, { username: 'bilal' });
    await until(async () => { await view(bilal, 'documents'); return bilal.locator(`${main} [data-act="doc-open"]`).count(); }, 'the shared document');
    await bilal.click(`${main} [data-act="doc-open"]`);
    await aisha.click(`${main} [data-act="doc-open"]`);
    await Promise.all([aisha.waitForSelector(text), bilal.waitForSelector(text)]);
    const type = async (page, at, words) => { await page.evaluate((n) => { const t = document.getElementById('cloud-doc-text'); t.focus(); t.setSelectionRange(n < 0 ? t.value.length : n, n < 0 ? t.value.length : n); }, at); await page.keyboard.type(words, { delay: 40 }); };
    await Promise.all([type(aisha, 0, 'from aisha: سلام '), type(bilal, -1, ' and from bilal: وعليكم السلام')]);
    const want = 'from aisha: سلام first line\n\nlast line and from bilal: وعليكم السلام';
    await until(async () => (await aisha.inputValue(text)) === want && (await bilal.inputValue(text)) === want, 'both to see everything').catch(async () => assert.deepStrictEqual([await aisha.inputValue(text), await bilal.inputValue(text)], [want, want]));
    await shot(aisha, 'document');
    await aisha.type(text, '!');
    await view(aisha, 'files'); // leaving at once still saves
    await until(async () => (await bilal.inputValue(text)).includes('!'), 'the last letter');
  });
  await test('messages with a file arrive, and the server holds no word of them', async () => {
    await view(bilal, 'messages');
    await view(aisha, 'messages');
    await aisha.click(`${main} [data-act="msg-new"]`);
    await dialog(aisha, { username: 'bilal' });
    await aisha.setInputFiles(`${main} .cloud-send [name="file"]`, { name: 'dua.txt', mimeType: 'text/plain', buffer: Buffer.from('a dua') });
    await aisha.fill(`${main} .cloud-send [name="text"]`, 'the secret <i>word</i>');
    await aisha.keyboard.press('Enter');
    await bilal.getByText('the secret <i>word</i>').waitFor();
    const [download] = await Promise.all([bilal.waitForEvent('download'), bilal.click(`${main} [data-act="msg-file"]`)]);
    assert.strictEqual(fs.readFileSync(await download.path(), 'utf8'), 'a dua');
    await bilal.fill(`${main} .cloud-send [name="text"]`, 'wa iyyaki');
    await bilal.keyboard.press('Enter');
    await aisha.getByText('wa iyyaki').waitFor();
    await shot(aisha, 'messages');
    const held = fs.readdirSync(path.join(work, 'data'), { recursive: true }).map((f) => path.join(work, 'data', f)).filter((f) => fs.statSync(f).isFile()).map((f) => fs.readFileSync(f, 'latin1')).join('');
    assert.ok(held.includes('bilal') && !/secret <i>|secret \\u003ci|wa iyyaki/.test(held));
  });
  await test('the command-line client can write to the window and back', async () => {
    const sync = (...args) => execFileSync(path.join(work, 'halal-sync'), ['-server', SERVER, '-user', 'khadija', '-identity', path.join(work, 'khadija.json'), ...args], { encoding: 'utf8', env: { ...process.env, HALAL_PASSWORD: 'a long password of khadija' } });
    await fetch(`${SERVER}/api/v1/auth/register`, { method: 'POST', body: JSON.stringify({ username: 'khadija', password: 'a long password of khadija' }) });
    sync('publish-keys');
    sync('send', 'aisha', 'from the terminal');
    await aisha.getByRole('button', { name: 'khadija' }).click();
    await aisha.getByText('from the terminal').waitFor();
    await aisha.fill(`${main} .cloud-send [name="text"]`, 'from the window');
    await aisha.keyboard.press('Enter');
    await aisha.locator('.cloud-bubble.mine', { hasText: 'from the window' }).waitFor();
    assert.match(sync('read'), /from the window/);
  });
  await test('a group reads what one of them writes', async () => {
    await aisha.click(`${main} [data-act="group-new"]`);
    await dialog(aisha, { name: 'Study circle', members: 'bilal, khadija' });
    await aisha.getByText('Study circle').first().waitFor();
    await aisha.fill(`${main} .cloud-send [name="text"]`, 'we meet after Asr');
    await aisha.keyboard.press('Enter');
    await bilal.getByRole('button', { name: 'Study circle' }).click();
    await bilal.getByText('we meet after Asr').waitFor();
  });
  await test('a video call connects and shows the other person', async () => {
    await aisha.getByRole('button', { name: 'bilal' }).click();
    await aisha.click(`${main} [data-act="call"][data-kind="video"]`);
    await bilal.getByText('aisha is calling you').waitFor();
    await dialog(bilal);
    for (const page of [aisha, bilal]) await page.waitForFunction(() => { const v = document.querySelector('.cloud-call [data-who]'); return v && v.videoWidth > 0 && v.currentTime > 0; });
    await shot(aisha, 'call');
    await aisha.click('.cloud-call [data-end]');
    await bilal.waitForSelector('.cloud-call', { state: 'detached' });
  });
  await test('passwords open only with the passphrase', async () => {
    await view(aisha, 'passwords');
    await aisha.fill(`${main} [name="passphrase"]`, 'ten or more letters');
    await aisha.fill(`${main} [name="again"]`, 'ten or more letters');
    await aisha.click(`${main} form button`);
    await aisha.click(`${main} [data-act="pass-add"]`);
    await dialog(aisha, { site: 'example.org', user: 'aisha', password: 'pa55-in-the-vault' });
    await aisha.getByText('example.org').waitFor();
    const held = await aisha.evaluate(async () => JSON.stringify(await cloudApi('GET', '/vault')));
    assert.ok(!/example|pa55/.test(held) && !/example|pa55/.test(Buffer.from(JSON.parse(held).blob, 'base64').toString('latin1')));
    await show(aisha);
    await view(aisha, 'passwords');
    await aisha.fill(`${main} [name="passphrase"]`, 'not the passphrase');
    await aisha.click(`${main} form button`);
    await aisha.getByText('does not open it').first().waitFor();
    await aisha.fill(`${main} [name="passphrase"]`, 'ten or more letters');
    await aisha.click(`${main} form button`);
    await aisha.getByText('example.org').waitFor();
    await shot(aisha, 'passwords');
  });
  await test('messages are still readable after the page opens again', async () => {
    await view(aisha, 'messages');
    await aisha.getByRole('button', { name: 'bilal' }).click();
    await aisha.getByText('wa iyyaki').waitFor();
  });
  await test('a backup brings a deleted file back', async () => {
    await view(aisha, 'backups');
    await aisha.click(`${main} [data-act="backup-now"]`);
    await aisha.waitForSelector(`${main} [data-act="backup-restore"]`);
    await shot(aisha, 'backups');
    await view(aisha, 'files');
    await aisha.click(`${main} [data-file="page.pdf"] [data-act="delete"]`);
    await dialog(aisha);
    await aisha.waitForSelector(`${main} [data-file="page.pdf"]`, { state: 'detached' });
    await view(aisha, 'backups');
    await aisha.click(`${main} [data-act="backup-restore"]`);
    await dialog(aisha);
    await aisha.getByText('Files restored').first().waitFor();
    await view(aisha, 'files');
    await aisha.waitForSelector(`${main} [data-file="page.pdf"]`);
  });
  await test('the account can be changed, downloaded and deleted', async () => {
    await view(bilal, 'account');
    await shot(bilal, 'account');
    await bilal.fill(`${main} [name="display_name"]`, 'Bilal');
    await bilal.click(`${main} [data-form="profile"] button`);
    await until(() => bilal.evaluate(async () => (await cloudApi('GET', '/profile')).profile.display_name === 'Bilal'), 'the new name');
    const [download] = await Promise.all([bilal.waitForEvent('download'), bilal.click(`${main} [data-act="export"]`)]);
    assert.strictEqual(fs.readFileSync(await download.path()).subarray(0, 2).toString(), 'PK');
    await bilal.click(`${main} [data-act="erase"]`);
    await dialog(bilal, { confirm: 'bilal', password: 'wrong password' });
    await until(async () => bilal.evaluate(() => Boolean(cloudUi.session)), 'the session');
    await bilal.click(`${main} [data-act="erase"]`);
    await dialog(bilal, { confirm: 'bilal', password: 'a long password of bilal' });
    await bilal.waitForSelector(`${main} [data-form="signin"]`);
  });
  await test('the window speaks Arabic', async () => {
    await aisha.evaluate(() => changeSystemLanguage('ar'));
    await aisha.getByText('ملفات هذا الجهاز').waitFor();
    await aisha.waitForSelector(`${main} [data-drop]`);
    await shot(aisha, 'arabic');
  });
  await test('no script error', async () => assert.deepStrictEqual(errors, []));

  await browser.close();
  children.forEach((c) => c.kill());
  fs.rmSync(work, { recursive: true, force: true });
  console.log(`\nCloud window: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
})().catch((e) => { console.error(e); children.forEach((c) => c.kill()); process.exit(1); });
