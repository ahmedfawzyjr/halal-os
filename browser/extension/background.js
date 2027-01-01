importScripts('common.js', 'bookmarks.js');

const KEEP_DAYS = 30;
const isWeb = (url) => /^https?:/.test(url || '') && !/^http:\/\/(127\.0\.0\.1|localhost)[:/]/.test(url);

// The worker is stopped when idle; the alarm wakes it every minute.
const schedule = () => chrome.alarms.create('minute', { periodInMinutes: 1 });
chrome.runtime.onInstalled.addListener(schedule);
chrome.runtime.onStartup.addListener(schedule);
chrome.alarms.onAlarm.addListener(() => tick());

async function tick(now = new Date()) {
  const jobs = await Promise.allSettled([countMinute(now), checkPrayers(now), syncBookmarks()]);
  for (const job of jobs) if (job.status === 'rejected') console.warn(job.reason);
}

// --- screen time ------------------------------------------------------------
/** Counts a minute for the site in front, when someone is there. */
async function countMinute(now) {
  const state = await chrome.idle.queryState(120);
  const window = await chrome.windows.getLastFocused({ populate: true });
  const tab = window.focused && window.tabs.find((t) => t.active);
  if (!tab || state === 'locked' || (state === 'idle' && !tab.audible) || !isWeb(tab.url) || tab.incognito) return;
  const { time = {} } = await chrome.storage.local.get('time');
  const day = time[dayKey(now)] ||= {};
  const host = new URL(tab.url).hostname.replace(/^www\./, '');
  day[host] = (day[host] || 0) + 1;
  for (const key of Object.keys(time).sort().slice(0, -KEEP_DAYS)) delete time[key];
  await chrome.storage.local.set({ time });
  await enforceLimit(tab);
}

async function limitReached() {
  const { parental } = await call(`${PROXY}/status`);
  if (!parental?.daily_limit_minutes) return false;
  const { lifted } = await chrome.storage.local.get('lifted'); // the day a parent allowed more
  return lifted !== dayKey() && (await screenTime()).total >= parental.daily_limit_minutes;
}
async function enforceLimit(tab) {
  if (isWeb(tab.url) && await limitReached()) await showBlocked(tab.id, tab.url, 'limit');
}
const showBlocked = (tabId, url, why) => chrome.tabs.update(tabId, { url: chrome.runtime.getURL(`blocked.html?${new URLSearchParams({ url, why })}`) });

chrome.webNavigation.onCommitted.addListener((d) => {
  if (d.frameId === 0) enforceLimit({ id: d.tabId, url: d.url }).catch(() => {});
});
// The proxy refuses an https site before it opens, which the browser shows only as a failed connection
chrome.webNavigation.onErrorOccurred.addListener(async (d) => {
  if (d.frameId !== 0 || !isWeb(d.url) || !d.error.includes('TUNNEL')) return;
  const verdict = await call(`${PROXY}/inspect?url=${encodeURIComponent(d.url)}`).catch(() => ({ allowed: true }));
  if (!verdict.allowed) showBlocked(d.tabId, d.url, `${verdict.category}: ${verdict.reason}`);
});

// --- prayer reminders -------------------------------------------------------
/** The badge counts the last hour down; a banner opens on the page when the time comes. */
async function checkPrayers(now) {
  const { prayers = { on: true }, next: known } = await chrome.storage.local.get(['prayers', 'next']);
  if (!prayers.on) return chrome.action.setBadgeText({ text: '' });
  const due = known && new Date(known.due_at);
  if (due && due <= now && now - due < 10 * 60000) {
    await chrome.storage.local.remove('next');
    await showBanner(known.title, known.body);
  }
  const { reminders } = await call(`${AI}/reminders/upcoming?limit=10`);
  const next = reminders.find((r) => r.kind === 'adhan');
  await chrome.storage.local.set({ next });
  const left = next ? Math.ceil((new Date(next.due_at) - now) / 60000) : Infinity;
  await chrome.action.setBadgeBackgroundColor({ color: '#0d4d3a' });
  await chrome.action.setBadgeText({ text: left <= 60 ? String(left) : '' });
}
async function showBanner(title, body) {
  const [tab] = await chrome.tabs.query({ active: true, lastFocusedWindow: true });
  if (!tab || !/^https?:/.test(tab.url || '')) return;
  await chrome.scripting.executeScript({
    target: { tabId: tab.id },
    args: [title, body],
    func: (heading, text) => {
      const host = document.createElement('div');
      host.id = 'safa-prayer-banner';
      const root = host.attachShadow({ mode: 'open' });
      root.innerHTML = `<style>div{all:initial;position:fixed;inset:16px 16px auto;z-index:2147483647;display:flex;gap:16px;align-items:center;padding:16px 20px;
        border-radius:12px;background:#0d4d3a;color:#f0f7f4;font:16px system-ui;box-shadow:0 8px 30px #0008}strong{font:600 18px system-ui;color:#f0c75e}span{flex:1}button{padding:8px 16px;border:0;border-radius:8px;background:#f0c75e;color:#1a1a1a;font:600 14px system-ui;cursor:pointer}</style>
        <div role="alert"><strong></strong><span></span><button>OK</button></div>`;
      root.querySelector('strong').textContent = heading;
      root.querySelector('span').textContent = text;
      root.querySelector('button').onclick = () => host.remove();
      document.documentElement.append(host);
    },
  });
}

// --- reader view ------------------------------------------------------------
async function openReader() {
  const [tab] = await chrome.tabs.query({ active: true, lastFocusedWindow: true });
  await chrome.scripting.executeScript({ target: { tabId: tab.id }, files: ['reader.js'] });
}
chrome.commands.onCommand.addListener((name) => { if (name === 'reader') openReader(); });
chrome.runtime.onMessage.addListener((message, sender, reply) => {
  const jobs = { reader: openReader, sync: () => syncBookmarks(true) };
  if (sender.id !== chrome.runtime.id || !jobs[message]) return false;
  jobs[message]().then((result) => reply({ result }), (e) => reply({ error: e.message }));
  return true;
});
