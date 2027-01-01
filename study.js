// "My worship" in the Islamic window: reading plans, memorization, the prayer log, reminders, the zakat
// record and charities. Everything is kept by the AI service on this computer (ai/api_routes.py).
// Loaded after amina.js.

const studyUi = { view: 'plans', currency: localStorage.getItem('halal_zakat_currency') || 'EGP', standard: 'gold', day: '', charity: '', surahs: null };
const studyName = (surah) => { const s = studyUi.surahs[surah - 1]; return aminaLang() === 'ar' ? s.name_ar : s.name_en; };
const studyVerse = (ref) => { const [s, a] = String(ref).split(':'); return `${studyName(s)} ${a}`; };
const studyDay = (d = new Date()) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
const studyMoney = (n, currency) => `\u2068${Number(n).toLocaleString(aminaLang(), { maximumFractionDigits: 2 })} ${currency}\u2069`;
const studyPrayers = { Fajr: 'الفجر', Dhuhr: 'الظهر', Asr: 'العصر', Maghrib: 'المغرب', Isha: 'العشاء' };
const studyStatus = { on_time: () => cloudT('On time', 'في وقتها'), late: () => cloudT('Made up', 'قضاء'), missed: () => cloudT('Missed', 'فاتت') };
const studyKinds = {
  cash: () => cloudT('Cash and savings', 'نقود ومدخرات'), gold: () => cloudT('Gold (grams)', 'ذهب (جرام)'), silver: () => cloudT('Silver (grams)', 'فضة (جرام)'),
  trade_goods: () => cloudT('Goods for sale', 'عروض تجارة'), investments: () => cloudT('Shares and funds', 'أسهم وصناديق'), receivable: () => cloudT('Money owed to you', 'ديون لك'), debt: () => cloudT('Debts you owe', 'ديون عليك'),
};
const studyCategories = {
  fuqara: () => cloudT('The poor', 'الفقراء'), masakin: () => cloudT('The needy', 'المساكين'), amilina: () => cloudT('Those who collect it', 'العاملون عليها'), muallafa: () => cloudT('Those whose hearts are won', 'المؤلفة قلوبهم'),
  riqab: () => cloudT('Freeing captives', 'في الرقاب'), gharimin: () => cloudT('Those in debt', 'الغارمون'), sabilillah: () => cloudT('In the cause of Allah', 'في سبيل الله'), ibnsabil: () => cloudT('The stranded traveller', 'ابن السبيل'),
};

const studyViews = {
  plans: () => cloudT('Reading plans', 'خطط القراءة'), memorize: () => cloudT('Memorization', 'الحفظ'), prayers: () => cloudT('Prayer log', 'سجل الصلاة'),
  reminders: () => cloudT('Reminders', 'التذكيرات'), zakat: () => cloudT('Zakat record', 'سجل الزكاة'), charities: () => cloudT('Charities', 'الجمعيات'), hadith: () => cloudT('Saved hadith', 'أحاديث محفوظة'),
};

async function renderStudy(view = studyUi.view) {
  studyUi.view = view;
  document.getElementById('study-nav').innerHTML = Object.entries(studyViews).map(([id, name]) => `<button type="button" class="amina-suggestion-chip${id === view ? ' active' : ''}" data-view="${id}"${id === view ? ' aria-current="page"' : ''}>${name()}</button>`).join('');
  const main = document.getElementById('study-main');
  try { studyUi.surahs ??= (await aiApi('GET', '/quran/meta')).surahs; await studyPages[view](main); } catch (e) { main.innerHTML = cloudEmpty(e.message) + cloudButton('ti-refresh', cloudT('Try again', 'أعد المحاولة'), 'again'); }
}

const studyPages = {
  async plans(main) {
    const { plans } = await aiApi('GET', '/quran/plans', { today: studyDay() });
    main.innerHTML = '<div class="cloud-list">' + (plans.map((p) => {
      const part = p.next;
      const what = part ? `${studyVerse(part.from)} ← ${studyVerse(part.to)}` : '';
      const behind = p.days_behind > 0 ? ` · ${cloudT(`${p.days_behind} days behind`, `متأخر ${p.days_behind} يوم`)}` : '';
      return cloudRow('ti-book-2', p.name, p.complete ? cloudT('Finished, praise be to God', 'اكتملت، الحمد لله') : `${cloudT('Day', 'اليوم')} ${part.day}/${p.days}: ${what}${behind}`,
        `<progress max="100" value="${Number(p.percent)}" aria-label="${cloudEsc(p.name)}"></progress>` + (part ? cloudButton('ti-book-2', cloudT('Read', 'اقرأ'), 'read', { from: part.from }) + cloudButton('ti-check', cloudT('Done', 'تم'), 'done', { id: p.id, day: part.day }) : '') + cloudButton('ti-trash', cloudT('Delete', 'حذف'), 'unplan', { id: p.id, name: p.name }, 'btn-icon'));
    }).join('') || cloudEmpty(cloudT('No plan yet.', 'لا توجد خطة بعد.'))) + '</div>' +
      aiForm('plan', cloudT('New plan', 'خطة جديدة'), cloudField('name', cloudT('Name', 'الاسم'), 'text', cloudT('Khatmah', 'ختمة'), 'required maxlength="100"') + cloudField('days', cloudT('Days', 'عدد الأيام'), 'number', 30, 'min="1" max="604" required') + cloudField('start', cloudT('First day', 'أول يوم'), 'date', studyDay(), 'required'), cloudT('Make plan', 'أنشئ الخطة'));
  },

  async memorize(main) {
    const { due, stats } = await aiApi('GET', '/quran/memorization', { today: studyDay() });
    main.innerHTML = `<p class="settings-row-desc">${cloudT('Verses', 'الآيات')}: ${stats.ayahs} · ${cloudT('To revise today', 'للمراجعة اليوم')}: ${stats.due} · ${cloudT('Firm', 'متقنة')}: ${stats.strong}${stats.retention_percent === null ? '' : ` · ${cloudT('Remembered', 'نسبة التذكر')}: ${stats.retention_percent}%`}</p><div class="cloud-list">` +
      (due.map((v) => `<article class="study-verse"><header>${cloudEsc(studyVerse(`${v.surah}:${v.ayah}`))}</header><details><summary>${cloudT('Recite it, then open to check', 'اقرأها من حفظك ثم افتح للتأكد')}</summary><p class="quran-verse-arabic" lang="ar" dir="rtl">${cloudEsc(v.ar)}</p></details><div class="cloud-row-actions">` +
        [[1, cloudT('Forgot', 'نسيت')], [3, cloudT('Hard', 'بصعوبة')], [4, cloudT('Good', 'جيد')], [5, cloudT('Perfect', 'متقن')]].map(([q, label]) => cloudButton('ti-check', label, 'review', { surah: v.surah, ayah: v.ayah, quality: q })).join('') + cloudButton('ti-trash', cloudT('Remove', 'إزالة'), 'forget', { surah: v.surah, ayah: v.ayah }, 'btn-icon') + '</div></article>').join('') ||
        cloudEmpty(stats.ayahs ? cloudT('Nothing to revise today.', 'لا مراجعة اليوم.') : cloudT('Add the verses you are memorizing. Each comes back just before you would forget it.', 'أضف الآيات التي تحفظها. تعود كل آية قبل أن تنساها.'))) + '</div>' +
      aiForm('memorize', cloudT('Add verses', 'أضف آيات'), aiSelect('surah', cloudT('Surah', 'السورة'), Array.from({ length: 114 }, (_, i) => [i + 1, `${i + 1}. ${studyName(i + 1)}`]), '') + cloudField('first', cloudT('From verse', 'من آية'), 'number', 1, 'min="1" max="286" required') + cloudField('last', cloudT('To verse', 'إلى آية'), 'number', 5, 'min="1" max="286" required'), cloudT('Add', 'أضف'));
  },

  async prayers(main) {
    const day = studyUi.day || studyDay();
    const [log, stats] = await Promise.all([aiApi('GET', '/prayer/log', { day }), aiApi('GET', '/prayer/stats', { days: 30, today: studyDay() })]);
    main.innerHTML = `<div class="cloud-inline">${cloudField('day', cloudT('Day', 'اليوم'), 'date', day, `max="${studyDay()}" data-day`)}</div><div class="cloud-list">` +
      Object.entries(log.prayers).map(([p, entry]) => cloudRow('ti-clock', aminaLang() === 'ar' ? studyPrayers[p] : p, entry ? studyStatus[entry.status]() + (entry.in_congregation ? ` · ${cloudT('in congregation', 'في جماعة')}` : '') : cloudT('Not written down', 'لم تُسجّل'),
        Object.entries(studyStatus).map(([id, name]) => cloudButton(id === 'missed' ? 'ti-x' : 'ti-check', name(), 'pray', { prayer: p, status: id }, entry?.status === id ? 'btn-primary' : '')).join('') + cloudButton('ti-users', cloudT('In congregation', 'في جماعة'), 'pray', { prayer: p, status: 'on_time', together: 1 }, entry?.in_congregation ? 'btn-primary' : ''))).join('') + '</div>' +
      `<p class="settings-row-desc">${cloudT('Last 30 days', 'آخر ٣٠ يومًا')}: ${cloudT('on time', 'في وقتها')} ${stats.counts.on_time} · ${cloudT('made up', 'قضاء')} ${stats.counts.late} · ${cloudT('missed', 'فاتت')} ${stats.counts.missed} · ${cloudT('in congregation', 'في جماعة')} ${stats.in_congregation} · ${cloudT('days in a row', 'أيام متتالية')} ${stats.streak_prayed}</p>`;
    main.querySelector('[data-day]').onchange = (e) => { studyUi.day = e.target.value; renderStudy(); };
  },

  async reminders(main) {
    const [s, { reminders }] = await Promise.all([aiApi('GET', '/reminders/settings'), aiApi('GET', '/reminders/upcoming', { limit: 6 })]);
    main.innerHTML = '<div class="cloud-list">' + reminders.map((r) => cloudRow('ti-bell', r.title, cloudDate(r.due_at))).join('') + '</div>' +
      aiForm('reminders', cloudT('Reminders', 'التذكيرات'), aiCheck('enabled', cloudT('Remind me', 'ذكّرني'), s.enabled) + aiCheck('adhan', cloudT('At each prayer', 'عند كل صلاة'), s.adhan) + aiCheck('iqama', cloudT('At the iqama', 'عند الإقامة'), s.iqama) + aiCheck('events', cloudT('Fasting days and Islamic dates', 'أيام الصيام والمناسبات'), s.events) + aiCheck('voice', cloudT('Say it aloud', 'انطق التذكير'), s.voice) +
        cloudField('before_minutes', cloudT('Minutes before the adhan (0: none)', 'دقائق قبل الأذان (٠: بدون)'), 'number', s.before_minutes, 'min="0" max="60"') +
        Object.entries(s.iqama_minutes).map(([p, m]) => cloudField(`iqama_${p}`, `${cloudT('Iqama after', 'الإقامة بعد')} ${aminaLang() === 'ar' ? studyPrayers[p] : p} (${cloudT('minutes', 'دقيقة')})`, 'number', m, 'min="0" max="90"')).join(''), cloudT('Save', 'حفظ'));
  },

  async zakat(main) {
    const { currency, standard } = studyUi;
    const [{ assets }, { payments }] = await Promise.all([aiApi('GET', '/zakat/assets'), aiApi('GET', '/zakat/payments')]);
    let result, problem;
    try { result = await aiApi('GET', '/zakat/assessment', { currency, standard }); } catch (e) { problem = e; }
    const metal = (kind) => kind === 'gold' || kind === 'silver';
    main.innerHTML = `<div class="cloud-inline">${cloudField('currency', cloudT('Currency', 'العملة'), 'text', currency, 'maxlength="3" pattern="[A-Za-z]{3}" data-currency')}${aiSelect('standard', cloudT('Nisab by', 'النصاب بـ'), [['gold', cloudT('Gold, 85 g', 'الذهب ٨٥ جم')], ['silver', cloudT('Silver, 595 g', 'الفضة ٥٩٥ جم')]], standard)}</div>` +
      (result ? `<div class="study-result"><strong>${result.zakat_due > 0 ? `${cloudT('Zakat due', 'الزكاة الواجبة')}: ${studyMoney(result.zakat_due, currency)}` : cloudT('No zakat is due: below the nisab', 'لا زكاة: أقل من النصاب')}</strong><span>${cloudT('Paid this year', 'المدفوع هذا العام')}: ${studyMoney(result.paid_this_hijri_year, currency)} · ${cloudT('Left', 'المتبقي')}: ${studyMoney(result.remaining, currency)}</span>${result.warnings.map((w) => `<small>${cloudEsc(w)}</small>`).join('')}</div>`
        : `<div class="study-result"><strong>${cloudEsc(problem.code === 'missing_price' ? cloudT('Write today’s price below; no price is guessed.', 'اكتب سعر اليوم أدناه؛ لا يُخمَّن أي سعر.') : problem.message)}</strong><small>${cloudEsc(problem.message)}</small></div>`) +
      '<div class="cloud-list">' + (assets.map((a) => cloudRow('ti-coin', a.label || studyKinds[a.kind](), `${studyKinds[a.kind]()} · ${metal(a.kind) ? `${a.amount} g${a.karat ? ` · ${a.karat}K` : ''}` : studyMoney(a.amount, a.currency)}${a.acquired_on ? ` · ${a.acquired_on}` : ''}${result?.hawl_pending.includes(a.id) ? ` · ${cloudT('less than a lunar year', 'لم يحل عليه الحول')}` : ''}`, cloudButton('ti-trash', cloudT('Delete', 'حذف'), 'unasset', { id: a.id }, 'btn-icon'))).join('') || cloudEmpty(cloudT('Write down what you own.', 'سجّل ما تملك.'))) + '</div>' +
      aiForm('asset', cloudT('Add property', 'أضف مالًا'), aiSelect('kind', cloudT('Kind', 'النوع'), Object.entries(studyKinds).map(([k, n]) => [k, n()]), 'cash') + cloudField('amount', cloudT('Amount (grams for metals)', 'المقدار (بالجرام للمعادن)'), 'number', '', 'min="0" step="any" required') + cloudField('karat', cloudT('Karat, for gold', 'العيار للذهب'), 'number', 24, 'min="1" max="24"') + cloudField('label', cloudT('Name', 'الاسم')) + cloudField('acquired_on', cloudT('Owned since', 'في ملكي منذ'), 'date'), cloudT('Add', 'أضف')) +
      aiForm('price', cloudT('Today’s price per gram', 'سعر الجرام اليوم'), aiSelect('metal', cloudT('Metal', 'المعدن'), [['gold', cloudT('Gold, 24 karat', 'ذهب عيار ٢٤')], ['silver', cloudT('Silver', 'فضة')]], standard) + cloudField('price_per_gram', `${cloudT('Price', 'السعر')} (${currency})`, 'number', '', 'min="0" step="any" required'), cloudT('Save', 'حفظ')) +
      `<h3 class="ai-title">${cloudT('Paid', 'المدفوع')}</h3><div class="cloud-list">` + (payments.map((p) => cloudRow('ti-receipt', `${studyMoney(p.amount, p.currency)} ${p.recipient}`, `${p.paid_on} · ${studyCategories[p.category]?.() || ''}`, cloudButton('ti-trash', cloudT('Delete', 'حذف'), 'unpay', { id: p.id }, 'btn-icon'))).join('') || cloudEmpty(cloudT('Nothing yet.', 'لا شيء بعد.'))) + '</div>' +
      aiForm('payment', cloudT('Write down a payment', 'سجّل دفعة'), cloudField('amount', `${cloudT('Amount', 'المبلغ')} (${currency})`, 'number', '', 'min="0" step="any" required') + cloudField('recipient', cloudT('To', 'إلى')) + aiSelect('category', cloudT('Category', 'المصرف'), Object.entries(studyCategories).map(([k, n]) => [k, n()]), 'fuqara') + cloudField('paid_on', cloudT('Day', 'اليوم'), 'date', studyDay(), 'required'), cloudT('Add', 'أضف'));
    main.querySelector('[data-currency]').onchange = (e) => { if (e.target.checkValidity()) { studyUi.currency = e.target.value.toUpperCase(); localStorage.setItem('halal_zakat_currency', studyUi.currency); renderStudy(); } };
    main.querySelector('[name="standard"]').onchange = (e) => { studyUi.standard = e.target.value; renderStudy(); };
  },

  async charities(main) {
    const c = await aiApi('GET', '/charities', { q: studyUi.charity, limit: 50 });
    main.innerHTML = aiForm('charity', cloudT('Search', 'بحث'), cloudField('q', cloudT('Name, city or cause', 'الاسم أو المدينة أو المجال'), 'search', studyUi.charity), cloudT('Search', 'بحث')) + '<div class="cloud-list">' +
      (c.charities.map((x) => cloudRow('ti-heart-handshake', x.name, [x.city, x.country, x.causes, x.accepts_zakat ? cloudT('accepts zakat', 'تقبل الزكاة') : '', `${cloudT('from', 'المصدر')}: ${x.source}`].filter(Boolean).join(' · '), x.url ? `<a class="btn btn-sm" target="_blank" rel="noopener noreferrer" href="${cloudEsc(x.url)}">${cloudT('Open', 'افتح')}</a>` : '')).join('') ||
        cloudEmpty(c.total_in_directory ? cloudT('Nothing found.', 'لا نتائج.') : cloudT('The list is empty. Halal OS recommends no charity by itself: add a list from a source that you trust.', 'القائمة فارغة. لا يرشّح Halal OS أي جمعية من نفسه: أضف قائمة من مصدر تثق به.'))) + '</div>' +
      aiForm('import', cloudT('Add a list (CSV or JSON)', 'أضف قائمة (CSV أو JSON)'), `<input type="file" name="file" accept=".csv,.json" required aria-label="${cloudT('File', 'الملف')}">` + cloudField('source', cloudT('Where is it from?', 'ما مصدرها؟'), 'text', '', 'required'), cloudT('Add', 'أضف')) +
      (c.total_in_directory ? cloudButton('ti-trash', cloudT('Empty the list', 'أفرغ القائمة'), 'uncharity') : '');
  },

  async hadith(main) {
    const [h, { bookmarks }] = await Promise.all([aiApi('GET', '/hadith/daily'), aiApi('GET', '/hadith/bookmarks')]);
    const card = (x, actions) => `<article class="study-verse"><header>${cloudEsc(x.book_ar || x.title_ar || '')} ${cloudEsc(x.ref || '')}</header><p lang="ar" dir="rtl">${cloudEsc(x.ar)}</p>${x.note ? `<small dir="auto">${cloudEsc(x.note)}</small>` : ''}<div class="cloud-row-actions">${actions}</div></article>`;
    const ids = (x) => ({ collection: x.collection ?? x.book, number: x.number });
    main.innerHTML = `<h3 class="ai-title">${cloudT('Hadith of the day', 'حديث اليوم')}</h3>` + card(h, cloudButton('ti-bookmark', cloudT('Save', 'احفظ'), 'mark', ids(h))) + `<h3 class="ai-title">${cloudT('Saved', 'المحفوظة')}</h3>` +
      (bookmarks.map((b) => card(b, cloudButton('ti-trash', cloudT('Remove', 'إزالة'), 'unmark', ids(b)))).join('') || cloudEmpty(cloudT('Nothing saved yet.', 'لا شيء محفوظ بعد.')));
  },
};

const studyActs = {
  again: () => {},
  read: async ({ from }) => { const [s, a] = from.split(':'); selectIslamicSubTab('quran'); await loadQuranSurah(Number(s)); document.getElementById(`verse-card-${s}-${a}`)?.scrollIntoView({ block: 'center' }); return 'stay'; },
  done: ({ id, day }) => aiApi('POST', '/quran/plans/day', { id: Number(id), day: Number(day), done: true }),
  unplan: async ({ id, name }) => { if (await cloudAsk(cloudT(`Delete “${name}”?`, `حذف «${name}»؟`), '', cloudT('Delete', 'حذف'))) await aiApi('DELETE', '/quran/plans', { id }); },
  review: ({ surah, ayah, quality }) => aiApi('POST', '/quran/memorization/review', { surah: Number(surah), ayah: Number(ayah), quality: Number(quality), today: studyDay() }),
  forget: ({ surah, ayah }) => aiApi('DELETE', '/quran/memorization', { surah, ayah }),
  pray: ({ prayer, status, together }) => aiApi('POST', '/prayer/log', { prayer, status, day: studyUi.day || studyDay(), in_congregation: Boolean(together) }),
  unasset: ({ id }) => aiApi('DELETE', '/zakat/assets', { id }),
  unpay: ({ id }) => aiApi('DELETE', '/zakat/payments', { id }),
  uncharity: async () => { if (await cloudAsk(cloudT('Empty the list?', 'إفراغ القائمة؟'), '', cloudT('Empty', 'أفرغ'))) await aiApi('DELETE', '/charities'); },
  mark: ({ collection, number }) => aiApi('POST', '/hadith/bookmarks', { collection, number: Number(number) }),
  unmark: ({ collection, number }) => aiApi('DELETE', '/hadith/bookmarks', { collection, number }),
};

const studyForms = {
  plan: (v) => aiApi('POST', '/quran/plans', { name: v.name, days: Number(v.days), start: v.start }),
  memorize: (v) => aiApi('POST', '/quran/memorization', { surah: Number(v.surah), first: Number(v.first), last: Number(v.last), today: studyDay() }),
  reminders: (v) => aiApi('POST', '/reminders/settings', {
    ...Object.fromEntries(['enabled', 'adhan', 'iqama', 'events', 'voice'].map((k) => [k, Boolean(v[k])])), before_minutes: Number(v.before_minutes), lang: aminaLang(),
    iqama_minutes: Object.fromEntries(Object.keys(studyPrayers).map((p) => [p, Number(v[`iqama_${p}`])])),
  }),
  asset: (v) => aiApi('POST', '/zakat/assets', { kind: v.kind, amount: Number(v.amount), label: v.label, acquired_on: v.acquired_on || null, ...(v.kind === 'gold' ? { karat: Number(v.karat) } : v.kind === 'silver' ? {} : { currency: studyUi.currency }) }),
  price: (v) => aiApi('POST', '/zakat/prices', { metal: v.metal, price_per_gram: Number(v.price_per_gram), currency: studyUi.currency, as_of: studyDay() }),
  payment: (v) => aiApi('POST', '/zakat/payments', { ...v, amount: Number(v.amount), currency: studyUi.currency }),
  charity: ({ q }) => { studyUi.charity = q; },
  import: async ({ file, source }) => { const r = await aiApi('POST', '/charities/import', { data: await file.text(), format: /\.json$/i.test(file.name) ? 'json' : 'csv', source }); showInsha(cloudT(`Added ${r.imported}, left out ${r.rejected_count}`, `أُضيف ${r.imported} واستُبعد ${r.rejected_count}`), 'info'); },
};

document.addEventListener('DOMContentLoaded', () => {
  aiWire(document.getElementById('study-main'), studyActs, studyForms, () => renderStudy());
  const names = () => {
    document.getElementById('lbl-isl-nav-study').textContent = cloudT('My worship', 'عبادتي');
    document.getElementById('lbl-isl-nav-hadith').textContent = cloudT('Hadith', 'الحديث');
  };
  names();
  new MutationObserver(() => { names(); if (studyUi.surahs) renderStudy(); }).observe(document.documentElement, { attributes: true, attributeFilter: ['lang'] });
  document.getElementById('study-nav').onclick = (e) => { const b = e.target.closest('[data-view]'); if (b) renderStudy(b.dataset.view); };
});
window.renderStudy = renderStudy;
