// Shared by the background worker and the pages of the extension.
const PROXY = 'http://127.0.0.1:8888/safa';
const AI = 'http://127.0.0.1:8088/api/v1';
const START = 'http://127.0.0.1:3000/start.html';

async function call(url, body) {
  const options = body ? { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) } : {};
  const res = await fetch(url, { ...options, signal: AbortSignal.timeout(8000) });
  const reply = await res.json();
  if (!res.ok) throw new Error(reply.error || `HTTP ${res.status}`);
  return reply.data ?? reply;
}

/** The local calendar day, the key of the screen-time record. */
const dayKey = (date = new Date()) => `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, '0')}-${String(date.getDate()).padStart(2, '0')}`;

async function screenTime(day = dayKey()) {
  const { time = {} } = await chrome.storage.local.get('time');
  const sites = time[day] || {};
  return { sites, total: Object.values(sites).reduce((a, b) => a + b, 0) };
}
const minutes = (n) => (n < 60 ? `${n} min` : `${Math.floor(n / 60)} h ${n % 60} min`);
