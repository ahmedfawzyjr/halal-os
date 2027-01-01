const $ = (id) => document.getElementById(id);
const say = (text) => { $('message').textContent = text; };
const attempt = (fn) => async (event) => { say(''); try { await fn(event); } catch (e) { say(e.message); } };
const form = $('parental');

function showStatus({ tor, tor_ready: ready, parental }) {
  $('tor').checked = tor;
  $('tor-note').textContent = tor ? (ready ? 'Sites see a Tor address, not yours.' : 'Tor is not running: no site will open.') : '';
  if (parental) {
    form.level.value = parental.level;
    for (const name of ['daily_limit_minutes', 'quiet_hour_start', 'quiet_hour_end']) form[name].value = parental[name] ?? '';
    form.extra_blocked_domains.value = parental.extra_blocked_domains.join('\n');
  }
  $('remove').disabled = !parental;
}
async function sendParental(extra) {
  const number = (name) => (form[name].value === '' ? null : Number(form[name].value));
  const blocked = form.extra_blocked_domains.value.split(/\s+/).filter(Boolean);
  showStatus(await call(`${PROXY}/parental`, {
    pin: form.pin.value, level: form.level.value, daily_limit_minutes: number('daily_limit_minutes'),
    quiet_hour_start: number('quiet_hour_start'), quiet_hour_end: number('quiet_hour_end'), extra_blocked_domains: blocked, ...extra,
  }));
  form.pin.value = '';
}
async function ask(job) {
  const { result, error } = await chrome.runtime.sendMessage(job);
  if (error) throw new Error(error);
  return result;
}

$('tor').onchange = attempt(async () => {
  try { showStatus(await call(`${PROXY}/tor`, { on: $('tor').checked })); } catch (e) { $('tor').checked = !$('tor').checked; throw e; }
});
$('prayers').onchange = attempt(() => chrome.storage.local.set({ prayers: { on: $('prayers').checked } }));
$('reader').onclick = attempt(async () => { await ask('reader'); window.close(); });
$('sync').onclick = attempt(async () => { $('sync-note').textContent = await ask('sync'); });
$('signin').onsubmit = attempt(async (event) => {
  event.preventDefault();
  await cloudSignIn(Object.fromEntries(new FormData(event.target)));
  event.target.reset();
  $('cloud').open = false;
  $('sync-note').textContent = await ask('sync');
});
form.onsubmit = attempt((event) => { event.preventDefault(); return sendParental({}); });
$('remove').onclick = attempt(() => sendParental({ remove: true }));

(async () => {
  const { prayers = { on: true }, next, cloud } = await chrome.storage.local.get(['prayers', 'next', 'cloud']);
  $('sync-note').textContent = cloud ? `Signed in to Halal Cloud as ${cloud.username}` : 'Not signed in to Halal Cloud';
  $('prayers').checked = prayers.on;
  if (next) $('next').textContent = `${next.title} — ${new Date(next.due_at).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}`;
  const { sites, total } = await screenTime();
  $('total').textContent = minutes(total);
  for (const [site, spent] of Object.entries(sites).sort((a, b) => b[1] - a[1]).slice(0, 5)) {
    const li = document.createElement('li');
    const [name, value] = [document.createElement('span'), document.createElement('span')];
    name.textContent = site; value.textContent = minutes(spent);
    li.append(name, value); $('sites').append(li);
  }
  await attempt(async () => showStatus(await call(`${PROXY}/status`)))();
})();
