// The Browser window: checks an address with the Safa proxy, opens it in the real browser, and holds
// the switches of the proxy (browser/src/proxy.rs). Loaded after study.js.

const SAFA = 'http://127.0.0.1:8888/safa';

async function safaApi(method, path, body) {
  let res;
  try { res = await fetch(SAFA + path, { method, ...(body && { headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) }) }); } catch (e) {
    throw new Error(cloudT('The Safa filter does not answer. Is its service running?', 'مرشّح صفا لا يجيب. هل خدمته تعمل؟'), { cause: e });
  }
  const answer = await res.json().catch(() => ({}));
  if (!res.ok) throw new Error(answer.error || `HTTP ${res.status}`);
  return answer;
}

/** An address as typed, or a search for the words. */
function safaAddress(text) {
  const words = text.trim();
  if (/^https?:\/\//i.test(words)) return words;
  if (/^[^\s/]+\.[a-z\u0600-\u06ff]{2,}(:\d+)?(\/\S*)?$/i.test(words)) return `https://${words}`;
  return `https://duckduckgo.com/?q=${encodeURIComponent(words)}`;
}

async function renderSafa() {
  const main = document.getElementById('safa-main');
  const search = aiForm('go', cloudT('Browse', 'تصفح'), cloudField('address', cloudT('Address or search words', 'العنوان أو كلمات البحث'), 'text', '', 'required dir="auto" autocomplete="off"'), cloudT('Open', 'افتح')) + '<p class="study-result" id="safa-refused" role="alert" hidden></p>';
  let s;
  try { s = await safaApi('GET', '/status'); } catch (e) { main.innerHTML = search + cloudEmpty(e.message) + cloudButton('ti-refresh', cloudT('Try again', 'أعد المحاولة'), 'again'); return; }
  const p = s.parental;
  const levels = [['family', cloudT('Family', 'عائلي')], ['strict', cloudT('Strict: also social networks', 'صارم: يشمل شبكات التواصل')]];
  main.innerHTML = search + '<div class="cloud-list">' +
    cloudRow('ti-shield-check', cloudT('Filter', 'المرشّح'), cloudT(`Working. ${s.blocked_domains} domains are refused, besides the faith rules.`, `يعمل. يرفض ${s.blocked_domains} نطاقًا، إضافة إلى القواعد الشرعية.`)) +
    cloudRow('ti-eye-off', cloudT('Tor', 'تور'), s.tor ? (s.tor_ready ? cloudT('On: sites do not see your address', 'يعمل: لا ترى المواقع عنوانك') : cloudT('Connecting…', 'جارٍ الاتصال…')) : cloudT('Off', 'متوقف'), cloudButton('ti-player-play', s.tor ? cloudT('Turn off', 'أوقف') : cloudT('Turn on', 'شغّل'), 'tor', { on: s.tor ? '' : 1 })) + '</div>' +
    aiForm('parental', cloudT('Children', 'الأطفال'),
      `<p class="settings-row-desc">${p ? cloudT('Parental control is on.', 'الرقابة الأبوية تعمل.') + (p.quiet_now ? ' ' + cloudT('It is quiet time now.', 'الآن وقت راحة.') : '') : cloudT('Parental control is off. Choose a PIN to turn it on.', 'الرقابة الأبوية متوقفة. اختر رمزًا لتشغيلها.')}</p>` +
      cloudField('pin', cloudT('PIN', 'الرمز'), 'password', '', 'required inputmode="numeric" autocomplete="off"') + aiSelect('level', cloudT('Level', 'المستوى'), levels, p?.level) +
      cloudField('quiet_hour_start', cloudT('Quiet from hour', 'راحة من الساعة'), 'number', p?.quiet_hour_start ?? '', 'min="0" max="23"') + cloudField('quiet_hour_end', cloudT('until hour', 'حتى الساعة'), 'number', p?.quiet_hour_end ?? '', 'min="0" max="23"') +
      cloudField('daily_limit_minutes', cloudT('Minutes a day', 'دقائق في اليوم'), 'number', p?.daily_limit_minutes ?? '', 'min="0" max="1440"') +
      aiArea('extra', cloudT('More sites to refuse, one per line', 'مواقع أخرى تُرفض، واحد في كل سطر'), (p?.extra_blocked_domains || []).join('\n'), 3) + (p ? aiCheck('remove', cloudT('Turn parental control off', 'أوقف الرقابة الأبوية'), false) : ''), cloudT('Save', 'حفظ'));
}

const safaActs = { again: () => {}, tor: ({ on }) => safaApi('POST', '/tor', { on: Boolean(on) }) };
const safaForms = {
  async go({ address }) {
    const url = safaAddress(address), box = document.getElementById('safa-refused');
    const tab = window.open('', '_blank'); // now, because a later one would be held as a pop-up
    let verdict;
    try { verdict = await safaApi('GET', `/inspect?url=${encodeURIComponent(url)}`); } catch { verdict = { allowed: true }; } // the browser itself is still filtered
    box.hidden = verdict.allowed;
    if (!verdict.allowed) { tab?.close(); box.textContent = `${cloudT('Refused', 'مرفوض')}: ${verdict.reason}`; return 'stay'; }
    if (tab) { tab.opener = null; tab.location.href = url; } else window.open(url, '_blank', 'noopener');
    return 'stay';
  },
  async parental(v) {
    await safaApi('POST', '/parental', {
      pin: v.pin, remove: Boolean(v.remove), level: v.level, quiet_hour_start: aiNumber(v.quiet_hour_start), quiet_hour_end: aiNumber(v.quiet_hour_end), daily_limit_minutes: aiNumber(v.daily_limit_minutes),
      extra_blocked_domains: v.extra.split('\n').map((l) => l.trim()).filter(Boolean),
    });
  },
};

document.addEventListener('DOMContentLoaded', () => {
  aiWire(document.getElementById('safa-main'), safaActs, safaForms, renderSafa);
  renderSafa();
  new MutationObserver(renderSafa).observe(document.documentElement, { attributes: true, attributeFilter: ['lang'] });
});
