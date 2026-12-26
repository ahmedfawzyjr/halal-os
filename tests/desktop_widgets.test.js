/**
 * ☪ Halal OS — Desktop Prayer & Date Widgets Test Suite
 * Runs the real widget code from app.js against the element ids that index.html really has,
 * with the clock and time zone pinned.
 */
process.env.TZ = 'Etc/GMT-2'; // Cairo winter time (UTC+2)

const assert = require('assert');
const fs = require('fs');
const path = require('path');
const vm = require('vm');

const ROOT = path.resolve(__dirname, '..');
const html = fs.readFileSync(path.join(ROOT, 'index.html'), 'utf8');
const appJs = fs.readFileSync(path.join(ROOT, 'app.js'), 'utf8');
let passed = 0;

function check(name, fn) {
  fn();
  passed++;
  console.log(`  \x1b[32m✔\x1b[0m ${name}`);
}

/** Source of a top-level declaration in app.js, up to its closing column-0 brace. */
function source(start) {
  const from = appJs.indexOf(`\n${start}`);
  assert(from !== -1, `app.js declares: ${start}`);
  const end = appJs.slice(from).match(/\n[}\]];?\n/);
  return appJs.slice(from, from + end.index + end[0].length);
}

/** Renders the widgets at `nowIso`; only ids present in index.html resolve to an element. */
function renderAt(nowIso, setupState = {}) {
  const elements = {};
  const makeEl = (extra = {}) => ({ textContent: '', dataset: {}, ...extra });
  const el = (id) => {
    if (!html.includes(`id="${id}"`)) return null;
    return (elements[id] ||= makeEl());
  };
  const items = [...html.matchAll(/class="widget-prayer-item[^"]*" data-prayer="(\w+)"/g)].map(([markup, key]) => {
    const item = makeEl({ dataset: { prayer: key }, active: /\bactive\b/.test(markup) });
    item.classList = { toggle: (cls, on) => { if (cls === 'active') item.active = on; } };
    return item;
  });
  const now = new Date(nowIso);
  class FixedDate extends Date {
    constructor(...args) { super(...(args.length ? args : [now.getTime()])); }
  }
  const warnings = [];
  const context = vm.createContext({
    Date: FixedDate,
    Math,
    setupState,
    console: { warn: (...a) => warnings.push(a.join(' ')) },
    document: {
      getElementById: el,
      querySelectorAll: (sel) => (sel === '#widget-prayer-list .widget-prayer-item' ? items : [])
    }
  });
  const code = ['const prayerSchedule = {', 'function syncLivePrayerSchedule(', 'function calculateAstronomicalPrayerTimes(',
    'const HIJRI_MONTH_NAMES = {', 'function gregorianToHijri(', 'function formatHijriDate(', 'function formatTime12h(',
    'function updateDesktopWidgets('].map(source).join('\n');
  vm.runInContext(`${code}\nupdateDesktopWidgets();`, context);
  assert.deepStrictEqual(warnings, [], 'widgets update without errors');
  return { text: (id) => el(id) && el(id).textContent, active: items.filter((i) => i.active).map((i) => i.dataset.prayer) };
}

console.log('\n☪ HALAL OS — DESKTOP PRAYER & DATE WIDGETS TEST SUITE\n');

check('Prayer widget shows times computed for today in Cairo', () => {
  const ui = renderAt('2026-12-26T13:00:00+02:00');
  assert.deepStrictEqual(
    ['fajr', 'sunrise', 'dhuhr', 'asr', 'maghrib', 'isha'].map((p) => ui.text(`w-${p}-time`)),
    ['05:16 AM', '06:49 AM', '11:56 AM', '02:44 PM', '05:02 PM', '06:25 PM']
  );
});

check('Prayer widget follows the configured location and changes with the date', () => {
  const winter = renderAt('2026-12-26T13:00:00+02:00').text('w-fajr-time');
  assert.notStrictEqual(renderAt('2026-06-26T13:00:00+02:00').text('w-fajr-time'), winter);
  const alex = renderAt('2026-12-26T13:00:00+02:00', { latitude: 31.2001, longitude: 29.9187 });
  assert.notStrictEqual(alex.text('w-fajr-time'), winter);
});

check('Only the next prayer is highlighted, wrapping to Fajr after Isha', () => {
  assert.deepStrictEqual(renderAt('2026-12-26T13:00:00+02:00').active, ['asr']);
  assert.deepStrictEqual(renderAt('2026-12-26T06:00:00+02:00').active, ['sunrise']);
  assert.deepStrictEqual(renderAt('2026-12-26T23:30:00+02:00').active, ['fajr']);
});

check('Hijri and Gregorian dates are today\'s, in the widget and the top bar', () => {
  const ui = renderAt('2026-12-26T13:00:00+02:00');
  assert.strictEqual(ui.text('widget-hijri-date-display'), '16 Rajab 1448');
  assert.strictEqual(ui.text('top-hijri-date'), '16 Rajab 1448');
  assert.strictEqual(ui.text('widget-gregorian-date-display'), 'Saturday, 26 December 2026');
});

check('Hijri conversion matches the ICU tabular Islamic calendar for 2020-2040', () => {
  const ctx = vm.createContext({ Math, Date });
  vm.runInContext(source('function gregorianToHijri('), ctx);
  const icu = new Intl.DateTimeFormat('en-u-ca-islamic-civil-nu-latn', { year: 'numeric', month: 'numeric', day: 'numeric' });
  for (let i = 0; i < 366 * 20; i++) {
    const d = new Date(2020, 0, 1 + i, 12);
    const p = Object.fromEntries(icu.formatToParts(d).map((x) => [x.type, x.value]));
    const h = ctx.gregorianToHijri(d);
    assert.strictEqual(`${h.day}/${h.month}/${h.year}`, `${p.day}/${p.month}/${p.year}`, d.toDateString());
  }
});

/** Renders the calendar tab at `nowIso` in `lang`. */
function calendarAt(nowIso, lang) {
  const els = Object.fromEntries(['calendar-days-grid', 'lbl-cal-hijri-month', 'lbl-cal-h-title', 'lbl-cal-h-desc', 'lbl-cal-h-tag']
    .filter((id) => html.includes(`id="${id}"`)).map((id) => [id, { textContent: '', innerHTML: '' }]));
  const now = new Date(nowIso);
  class FixedDate extends Date {
    constructor(...args) { super(...(args.length ? args : [now.getTime()])); }
  }
  const ctx = vm.createContext({ Date: FixedDate, Math, Intl, setupState: { lang }, document: { getElementById: (id) => els[id] || null } });
  vm.runInContext(['const HIJRI_MONTH_NAMES = {', 'function gregorianToHijri(', 'const HIJRI_EVENTS = [', 'const UPCOMING_LABEL = {',
    'function hijriMonthTitle(', 'function nextHijriEvent(', 'function renderHijriCalendar('].map(source).join('\n') + '\nrenderHijriCalendar();', ctx);
  const grid = els['calendar-days-grid'].innerHTML;
  return {
    blanks: (grid.match(/data-blank/g) || []).length,
    days: [...grid.matchAll(/data-day="(\d+)" data-date="([\d-]+)"/g)].map(([, d, g]) => `${d}=${g}`),
    today: [...grid.matchAll(/aria-current="date" data-day="(\d+)"/g)].map(([, d]) => d),
    month: els['lbl-cal-hijri-month'].textContent,
    title: els['lbl-cal-h-title'].textContent, desc: els['lbl-cal-h-desc'].textContent, tag: els['lbl-cal-h-tag'].textContent
  };
}

check('Calendar tab shows the current Hijri month under the right weekdays', () => {
  const cal = calendarAt('2026-12-26T13:00:00+02:00', 'en'); // Saturday, 16 Rajab 1448
  assert.strictEqual(cal.month, 'Rajab 1448');
  assert.deepStrictEqual(cal.today, ['16']);
  assert.strictEqual(cal.days.length, 30);
  assert.strictEqual(cal.days[0], '1=2026-12-11');
  assert.strictEqual(cal.blanks, 5); // 11 December 2026 is a Friday, the grid starts on Sunday
  assert.strictEqual(cal.days[29], '30=2027-01-09');
  assert.strictEqual(calendarAt('2027-01-20T13:00:00+02:00', 'en').days.length, 29); // Shaban
});

check('Calendar tab announces the next real event, in the system language', () => {
  const en = calendarAt('2026-12-26T13:00:00+02:00', 'en');
  assert.strictEqual(en.title, 'Upcoming: Start of Ramadan');
  assert.strictEqual(en.desc, '1 Ramadan 1448 · 8 February 2027');
  assert.strictEqual(en.tag, 'in 44 days');
  const ar = calendarAt('2026-12-26T13:00:00+02:00', 'ar');
  assert.strictEqual(ar.month, 'رجب 1448');
  assert.strictEqual(ar.title, 'المناسبة القادمة: بداية شهر رمضان');
  assert.strictEqual(calendarAt('2027-02-08T13:00:00+02:00', 'en').tag, 'today');
  for (const lang of ['ur', 'fr', 'id']) assert(!/undefined/.test(JSON.stringify(calendarAt('2026-12-26T13:00:00+02:00', lang))), lang);
});

check('Changing the language redraws the calendar tab, and no fixed month is left', () => {
  assert(source('function changeSystemLanguage(').includes('renderHijriCalendar()'));
  assert.strictEqual(appJs.split('\nfunction renderHijriCalendar(').length, 2, 'declared once');
  assert(!/id="lbl-cal-h[^"]*"[^>]*>[^<]*1447/.test(html) && !/lblCalH\w*:/.test(appJs));
});

check('index.html ships no made-up prayer times or dates in the widgets', () => {
  for (const id of ['w-fajr-time', 'w-sunrise-time', 'w-dhuhr-time', 'w-asr-time', 'w-maghrib-time', 'w-isha-time',
    'top-hijri-date', 'widget-hijri-date-display', 'widget-gregorian-date-display']) {
    const [, text] = html.match(new RegExp(`id="${id}"[^>]*>([^<]*)<`));
    assert(!/\d/.test(text), `${id} placeholder has no digits (got "${text}")`);
  }
});

console.log(`\nSummary: ${passed} passed, 0 failed.\n`);
