'use strict';

const MOSQUE_CITIES = {
  cairo:    { nameAr: 'القاهرة',         lat: 30.0444, lon: 31.2357, tz: 2, fajr: 19.5, isha: 17.5, iqama: { Fajr: 20, Dhuhr: 15, Asr: 15, Maghrib: 10, Isha: 15 } },
  makkah:   { nameAr: 'مكة المكرمة',     lat: 21.4225, lon: 39.8262, tz: 3, fajr: 18.5, ishaMin: 90, iqama: { Fajr: 25, Dhuhr: 20, Asr: 20, Maghrib: 10, Isha: 20 } },
  madinah:  { nameAr: 'المدينة المنورة', lat: 24.4672, lon: 39.6112, tz: 3, fajr: 18.5, ishaMin: 90, iqama: { Fajr: 25, Dhuhr: 20, Asr: 20, Maghrib: 10, Isha: 20 } },
  istanbul: { nameAr: 'إسطنبول',         lat: 41.0082, lon: 28.9784, tz: 3, fajr: 18.0, isha: 17.0, iqama: { Fajr: 20, Dhuhr: 15, Asr: 15, Maghrib: 10, Isha: 15 } },
  london:   { nameAr: 'لندن',            lat: 51.5074, lon: -0.1278, tz: 0, fajr: 18.0, isha: 17.0, iqama: { Fajr: 20, Dhuhr: 15, Asr: 15, Maghrib: 10, Isha: 15 } },
  jakarta:  { nameAr: 'جاكرتا',          lat: -6.2088, lon: 106.8456, tz: 7, fajr: 20.0, isha: 18.0, iqama: { Fajr: 15, Dhuhr: 10, Asr: 10, Maghrib: 10, Isha: 10 } }
};

const MOSQUE_HADITHS = [
  '«صلاة الجماعة تفضل صلاة الفذ بسبع وعشرين درجة» — متفق عليه',
  '«إنما الأعمال بالنيات وإنما لكل امرئ ما نوى» — صحيح البخاري',
  '«من سلك طريقاً يلتمس فيه علماً سهل الله له به طريقاً إلى الجنة» — صحيح مسلم',
  '«المسلم من سلم المسلمون من لسانه ويده» — صحيح البخاري',
  '«تبسمك في وجه أخيك لك صدقة» — سنن الترمذي'
];

function _d2r(d) { return (d * Math.PI) / 180; }
function _r2d(r) { return (r * 180) / Math.PI; }

function _julianDate(year, month, day) {
  let y = year; let m = month;
  if (m <= 2) { y -= 1; m += 12; }
  const A = Math.floor(y / 100);
  const B = 2 - A + Math.floor(A / 4);
  return Math.floor(365.25 * (y + 4716)) + Math.floor(30.6001 * (m + 1)) + day + B - 1524.5;
}

function _solarPos(jd) {
  const D = jd - 2451545.0;
  const g = (357.529 + 0.98560028 * D) % 360;
  const q = (280.459 + 0.98564736 * D) % 360;
  const L = (q + 1.915 * Math.sin(_d2r(g)) + 0.02 * Math.sin(_d2r(2 * g))) % 360;
  const e = 23.439 - 0.00000036 * D;
  const ra = _r2d(Math.atan2(Math.cos(_d2r(e)) * Math.sin(_d2r(L)), Math.cos(_d2r(L)))) / 15.0;
  const decl = _r2d(Math.asin(Math.sin(_d2r(e)) * Math.sin(_d2r(L))));
  let eqt = (q / 15.0) - ((ra % 24) + 24) % 24;
  if (eqt > 12) eqt -= 24;
  if (eqt < -12) eqt += 24;
  return { decl, eqt };
}

function _hourAngle(lat, decl, angle) {
  const num = -Math.sin(_d2r(angle)) - Math.sin(_d2r(lat)) * Math.sin(_d2r(decl));
  const den = Math.cos(_d2r(lat)) * Math.cos(_d2r(decl));
  const c = Math.max(-1, Math.min(1, num / den));
  return _r2d(Math.acos(c)) / 15.0;
}

function formatHHMM(hoursFloat) {
  const totalMin = Math.round((((hoursFloat % 24) + 24) % 24) * 60) % 1440;
  const h = String(Math.floor(totalMin / 60)).padStart(2, '0');
  const m = String(totalMin % 60).padStart(2, '0');
  return `${h}:${m}`;
}

function computeMosqueSchedule(cityKey, dateObj) {
  const cfg = MOSQUE_CITIES[cityKey] || MOSQUE_CITIES.cairo;
  const d = dateObj || new Date();
  const jd = _julianDate(d.getFullYear(), d.getMonth() + 1, d.getDate()) - cfg.lon / 360.0;
  const { decl, eqt } = _solarPos(jd);
  const dhuhr = 12 + cfg.tz - cfg.lon / 15.0 - eqt;
  const sunHalf = _hourAngle(cfg.lat, decl, 0.833);
  const sunrise = dhuhr - sunHalf;
  const maghrib = dhuhr + sunHalf;
  const fajr = dhuhr - _hourAngle(cfg.lat, decl, cfg.fajr);
  const asrAngle = -_r2d(Math.atan(1.0 / (1.0 + Math.tan(_d2r(Math.abs(cfg.lat - decl))))));
  const asr = dhuhr + _hourAngle(cfg.lat, decl, asrAngle);
  const isha = cfg.ishaMin ? (maghrib + cfg.ishaMin / 60.0) : (dhuhr + _hourAngle(cfg.lat, decl, cfg.isha));

  const prayers = [
    { key: 'Fajr',    nameAr: 'الفجر',  adhan: fajr,    iqamaOffsetMin: cfg.iqama.Fajr },
    { key: 'Shuruq',  nameAr: 'الشروق', adhan: sunrise, iqamaOffsetMin: 0 },
    { key: 'Dhuhr',   nameAr: 'الظهر',  adhan: dhuhr,   iqamaOffsetMin: cfg.iqama.Dhuhr },
    { key: 'Asr',     nameAr: 'العصر',  adhan: asr,     iqamaOffsetMin: cfg.iqama.Asr },
    { key: 'Maghrib', nameAr: 'المغرب', adhan: maghrib, iqamaOffsetMin: cfg.iqama.Maghrib },
    { key: 'Isha',    nameAr: 'العشاء', adhan: isha,    iqamaOffsetMin: cfg.iqama.Isha }
  ].map((p) => ({
    ...p,
    adhanText: formatHHMM(p.adhan),
    iqamaText: p.iqamaOffsetMin > 0 ? formatHHMM(p.adhan + p.iqamaOffsetMin / 60.0) : '—'
  }));
  return { city: cfg.nameAr, isFriday: d.getDay() === 5, prayers };
}

function gregorianToHijriText(dateObj) {
  const jd = Math.floor(_julianDate(dateObj.getFullYear(), dateObj.getMonth() + 1, dateObj.getDate()) + 0.5);
  let l = jd - 1948440 + 10632;
  const n = Math.trunc((l - 1) / 10631);
  l = l - 10631 * n + 354;
  const j = Math.trunc((10985 - l) / 5316) * Math.trunc((50 * l) / 17719) + Math.trunc(l / 5670) * Math.trunc((43 * l) / 15238);
  l = l - Math.trunc((30 - j) / 15) * Math.trunc((17719 * j) / 50) - Math.trunc(j / 16) * Math.trunc((15238 * j) / 43) + 29;
  const month = Math.trunc((24 * l) / 709);
  const day = l - Math.trunc((709 * month) / 24);
  const year = 30 * n + j - 30;
  const months = ['', 'محرم', 'صفر', 'ربيع الأول', 'ربيع الآخر', 'جمادى الأولى', 'جمادى الآخرة', 'رجب', 'شعبان', 'رمضان', 'شوال', 'ذو القعدة', 'ذو الحجة'];
  return `${day} ${months[month] || month} ${year} هـ`;
}

if (typeof window !== 'undefined' && typeof document !== 'undefined') {
  let activeCity = 'cairo';
  let hadithIdx = 0;

  function renderMosque() {
    const now = new Date();
    const sched = computeMosqueSchedule(activeCity, now);
    document.getElementById('liveClock').textContent = now.toTimeString().slice(0, 8);
    document.getElementById('dateLine').textContent = `${sched.city} — ${gregorianToHijriText(now)} | ${now.toISOString().slice(0, 10)}`;
    document.getElementById('jumuahNote').textContent = sched.isFriday ? '🕌 اليوم يوم الجمعة — لا تنس قراءة سورة الكهف والإكثار من الصلاة على النبي ﷺ' : '';

    const nowHours = now.getHours() + now.getMinutes() / 60 + now.getSeconds() / 3600;
    const fard = sched.prayers.filter((p) => p.key !== 'Shuruq');
    const nextP = fard.find((p) => p.adhan > nowHours) || { ...fard[0], adhan: fard[0].adhan + 24 };
    const remSec = Math.max(0, Math.round((nextP.adhan - nowHours) * 3600));
    const rh = String(Math.floor(remSec / 3600)).padStart(2, '0');
    const rm = String(Math.floor((remSec % 3600) / 60)).padStart(2, '0');
    const rs = String(remSec % 60).padStart(2, '0');
    document.getElementById('nextLabel').textContent = `المتبقي على أذان ${nextP.nameAr} (الإقامة بعد ${nextP.iqamaOffsetMin} دقيقة)`;
    document.getElementById('countdownTimer').textContent = `${rh}:${rm}:${rs}`;

    const grid = document.getElementById('prayerGrid');
    grid.innerHTML = sched.prayers.map((p) => `
      <div class="prayer-card ${p.key === nextP.key ? 'active' : ''}">
        <div class="prayer-name">${p.nameAr}</div>
        <div class="prayer-adhan">${p.adhanText}</div>
        <div class="prayer-iqama">${p.iqamaOffsetMin > 0 ? 'الإقامة: ' + p.iqamaText : 'شروق الشمس'}</div>
      </div>`).join('');
  }

  document.getElementById('citySelect').addEventListener('change', (e) => { activeCity = e.target.value; renderMosque(); });
  document.getElementById('contrastBtn').addEventListener('click', () => document.body.classList.toggle('high-contrast'));
  document.getElementById('fsBtn').addEventListener('click', () => {
    if (!document.fullscreenElement) document.documentElement.requestFullscreen().catch(() => {});
    else document.exitFullscreen().catch(() => {});
  });
  document.getElementById('hadithTicker').textContent = MOSQUE_HADITHS[0];
  setInterval(() => {
    hadithIdx = (hadithIdx + 1) % MOSQUE_HADITHS.length;
    document.getElementById('hadithTicker').textContent = MOSQUE_HADITHS[hadithIdx];
  }, 15000);
  renderMosque();
  setInterval(renderMosque, 1000);
}

if (typeof module !== 'undefined' && module.exports) {
  module.exports = { MOSQUE_CITIES, computeMosqueSchedule, gregorianToHijriText, formatHHMM };
}
