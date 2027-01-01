'use strict';

const KAABA = { lat: 21.422487, lon: 39.826206 };

const CALC_METHODS = {
  egyptian: { label: 'Egyptian General Authority', fajr: 19.5, isha: 17.5 },
  mwl:      { label: 'Muslim World League', fajr: 18.0, isha: 17.0 },
  isna:     { label: 'ISNA (North America)', fajr: 15.0, isha: 15.0 },
  umm_al_qura: { label: 'Umm al-Qura (Makkah)', fajr: 18.5, ishaMin: 90 },
  karachi:  { label: 'Univ. of Islamic Sciences Karachi', fajr: 18.0, isha: 18.0 },
  tehran:   { label: 'Tehran Institute', fajr: 17.7, isha: 14.0 },
  diyanet:  { label: 'Diyanet (Turkey)', fajr: 18.0, isha: 17.0 },
  singapore:{ label: 'MUIS (Singapore)', fajr: 20.0, isha: 18.0 },
  jakim:    { label: 'JAKIM (Malaysia)', fajr: 20.0, isha: 18.0 },
  uoif:     { label: 'UOIF (France)', fajr: 12.0, isha: 12.0 },
  russia:   { label: 'SAMR (Russia)', fajr: 16.0, isha: 15.0 },
  kuwait:   { label: 'Kuwait', fajr: 18.0, isha: 17.5 }
};

const MOBILE_CITIES = {
  cairo:    { name: 'القاهرة', lat: 30.0444, lon: 31.2357, tz: 2, method: 'egyptian' },
  makkah:   { name: 'مكة المكرمة', lat: 21.4225, lon: 39.8262, tz: 3, method: 'umm_al_qura' },
  london:   { name: 'لندن', lat: 51.5074, lon: -0.1278, tz: 0, method: 'mwl' },
  new_york: { name: 'نيويورك', lat: 40.7128, lon: -74.0060, tz: -5, method: 'isna' },
  istanbul: { name: 'إسطنبول', lat: 41.0082, lon: 28.9784, tz: 3, method: 'diyanet' },
  jakarta:  { name: 'جاكرتا', lat: -6.2088, lon: 106.8456, tz: 7, method: 'singapore' }
};

function d2r(d) { return (d * Math.PI) / 180; }
function r2d(r) { return (r * 180) / Math.PI; }

function julianDay(year, month, day) {
  let y = year; let m = month;
  if (m <= 2) { y -= 1; m += 12; }
  const A = Math.floor(y / 100);
  const B = 2 - A + Math.floor(A / 4);
  return Math.floor(365.25 * (y + 4716)) + Math.floor(30.6001 * (m + 1)) + day + B - 1524.5;
}

function solarPos(jd) {
  const D = jd - 2451545.0;
  const g = (357.529 + 0.98560028 * D) % 360;
  const q = (280.459 + 0.98564736 * D) % 360;
  const L = (q + 1.915 * Math.sin(d2r(g)) + 0.02 * Math.sin(d2r(2 * g))) % 360;
  const e = 23.439 - 0.00000036 * D;
  const ra = r2d(Math.atan2(Math.cos(d2r(e)) * Math.sin(d2r(L)), Math.cos(d2r(L)))) / 15.0;
  const decl = r2d(Math.asin(Math.sin(d2r(e)) * Math.sin(d2r(L))));
  let eqt = (q / 15.0) - (((ra % 24) + 24) % 24);
  if (eqt > 12) eqt -= 24;
  if (eqt < -12) eqt += 24;
  return { decl, eqt };
}

function hourAngle(lat, decl, angle) {
  const num = -Math.sin(d2r(angle)) - Math.sin(d2r(lat)) * Math.sin(d2r(decl));
  const den = Math.cos(d2r(lat)) * Math.cos(d2r(decl));
  return r2d(Math.acos(Math.max(-1, Math.min(1, num / den)))) / 15.0;
}

function fmtTime(hFloat) {
  const mTotal = Math.round((((hFloat % 24) + 24) % 24) * 60) % 1440;
  return `${String(Math.floor(mTotal / 60)).padStart(2, '0')}:${String(mTotal % 60).padStart(2, '0')}`;
}

function calculatePrayerTimes(lat, lon, tz, dateObj, methodKey, asrHanafi) {
  const m = CALC_METHODS[methodKey] || CALC_METHODS.egyptian;
  const d = dateObj || new Date();
  const jd = julianDay(d.getFullYear(), d.getMonth() + 1, d.getDate()) - lon / 360.0;
  const { decl, eqt } = solarPos(jd);
  const dhuhr = 12 + tz - lon / 15.0 - eqt;
  const halfDay = hourAngle(lat, decl, 0.833);
  const shuruq = dhuhr - halfDay;
  const maghrib = dhuhr + halfDay;
  const fajr = dhuhr - hourAngle(lat, decl, m.fajr);
  const shadow = asrHanafi ? 2.0 : 1.0;
  const asrAngle = -r2d(Math.atan(1.0 / (shadow + Math.tan(d2r(Math.abs(lat - decl))))));
  const asr = dhuhr + hourAngle(lat, decl, asrAngle);
  const isha = m.ishaMin ? (maghrib + m.ishaMin / 60.0) : (dhuhr + hourAngle(lat, decl, m.isha));
  return {
    Fajr: fmtTime(fajr),
    Shuruq: fmtTime(shuruq),
    Dhuhr: fmtTime(dhuhr),
    Asr: fmtTime(asr),
    Maghrib: fmtTime(maghrib),
    Isha: fmtTime(isha)
  };
}

function calculateQibla(lat, lon) {
  const phi1 = d2r(lat); const phi2 = d2r(KAABA.lat);
  const dLon = d2r(KAABA.lon - lon);
  const y = Math.sin(dLon);
  const x = Math.cos(phi1) * Math.tan(phi2) - Math.sin(phi1) * Math.cos(dLon);
  const bearing = ((r2d(Math.atan2(y, x)) % 360) + 360) % 360;
  const R = 6371.0;
  const dLat = d2r(KAABA.lat - lat);
  const a = Math.sin(dLat / 2) ** 2 + Math.cos(phi1) * Math.cos(phi2) * Math.sin(dLon / 2) ** 2;
  const distanceKm = R * 2 * Math.atan2(Math.sqrt(a), Math.sqrt(1 - a));
  return { bearingDeg: Math.round(bearing * 100) / 100, distanceKm: Math.round(distanceKm * 10) / 10 };
}

/**
 * Compass directions (degrees from north, clockwise) from a W3C orientation reading.
 * `top` is where the upper edge points, for a phone lying flat; `camera` is where the
 * back camera looks, for a phone held upright.
 */
function headings(alpha, beta, gamma) {
  const [a, b, g] = [alpha, beta, gamma].map(d2r);
  const degrees = (east, north) => (r2d(Math.atan2(east, north)) + 360) % 360;
  const east = Math.cos(a) * Math.sin(g) + Math.cos(g) * Math.sin(a) * Math.sin(b);
  const north = Math.sin(a) * Math.sin(g) - Math.cos(a) * Math.cos(g) * Math.sin(b);
  return { top: degrees(-Math.cos(b) * Math.sin(a), Math.cos(a) * Math.cos(b)), camera: degrees(-east, -north) };
}

/** How far to turn: negative is left, positive is right, in -180..180. */
const turnTo = (bearing, heading) => ((bearing - heading + 540) % 360) - 180;

function calculateZakat({ cash = 0, goldGrams = 0, silverGrams = 0, debts = 0, goldPrice = 75, silverPrice = 0.95, standard = 'gold' }) {
  const totalAssets = Number(cash) + Number(goldGrams) * goldPrice + Number(silverGrams) * silverPrice;
  const netWealth = Math.max(0, totalAssets - Number(debts));
  const nisab = standard === 'silver' ? 595 * silverPrice : 85 * goldPrice;
  const eligible = netWealth >= nisab;
  return {
    netWealth: Math.round(netWealth * 100) / 100,
    nisab: Math.round(nisab * 100) / 100,
    eligible,
    zakatDue: eligible ? Math.round(netWealth * 0.025 * 100) / 100 : 0
  };
}

if (typeof window !== 'undefined' && typeof document !== 'undefined') {
  const QADA_KEY = 'halal_mobile_qada_v1';
  const defaultQada = { Fajr: 0, Dhuhr: 0, Asr: 0, Maghrib: 0, Isha: 0 };
  const readQada = () => { try { return { ...defaultQada, ...JSON.parse(localStorage.getItem(QADA_KEY) || '{}') }; } catch { return { ...defaultQada }; } };
  const saveQada = (q) => { try { localStorage.setItem(QADA_KEY, JSON.stringify(q)); } catch {} };

  if ('serviceWorker' in navigator) {
    navigator.serviceWorker.register('./sw.js').catch(() => {});
  }

  let fontScale = 1.0;
  document.getElementById('themeBtn').addEventListener('click', () => document.body.classList.toggle('light-theme'));
  document.getElementById('contrastBtn').addEventListener('click', () => document.body.classList.toggle('high-contrast'));
  document.getElementById('fontPlusBtn').addEventListener('click', () => {
    fontScale = Math.min(1.4, Math.round((fontScale + 0.1) * 10) / 10);
    document.documentElement.style.setProperty('--font-scale', String(fontScale));
  });
  document.getElementById('dirBtn').addEventListener('click', () => {
    const html = document.documentElement;
    const isRtl = html.dir === 'rtl';
    html.dir = isRtl ? 'ltr' : 'rtl';
    html.lang = isRtl ? 'en' : 'ar';
  });

  document.querySelectorAll('nav.tabbar button').forEach((btn) => {
    btn.addEventListener('click', () => {
      document.querySelectorAll('nav.tabbar button').forEach((b) => b.setAttribute('aria-selected', 'false'));
      document.querySelectorAll('.panel').forEach((p) => p.classList.remove('active'));
      btn.setAttribute('aria-selected', 'true');
      document.getElementById(`panel-${btn.dataset.tab}`).classList.add('active');
    });
  });

  function renderPrayerAndQibla() {
    const c = MOBILE_CITIES[document.getElementById('citySel').value] || MOBILE_CITIES.cairo;
    const method = document.getElementById('methodSel').value || c.method;
    const times = calculatePrayerTimes(c.lat, c.lon, c.tz, new Date(), method, false);
    const labels = { Fajr: 'الفجر', Shuruq: 'الشروق', Dhuhr: 'الظهر', Asr: 'العصر', Maghrib: 'المغرب', Isha: 'العشاء' };
    document.getElementById('prayerList').innerHTML = Object.entries(times)
      .map(([k, v]) => `<div class="list-item"><span>${labels[k]}</span><strong>${v}</strong></div>`).join('');

    const q = calculateQibla(c.lat, c.lon);
    document.getElementById('qiblaInfo').textContent = `الاتجاه: ${q.bearingDeg}° من الشمال | المسافة إلى الكعبة: ${q.distanceKm} كم`;
    document.getElementById('qiblaNeedle').style.transform = `rotate(${q.bearingDeg}deg)`;
  }

  document.getElementById('citySel').addEventListener('change', () => { here = null; renderPrayerAndQibla(); });
  document.getElementById('methodSel').addEventListener('change', renderPrayerAndQibla);

  // --- Qibla with the compass and the camera ---
  const FIELD_OF_VIEW = 60; // degrees across the picture; phones differ a little
  const info = document.getElementById('qiblaInfo'), view = document.getElementById('qiblaView');
  let here = null, stream = null;
  const bearing = () => { const c = here || MOBILE_CITIES[document.getElementById('citySel').value] || MOBILE_CITIES.cairo; return calculateQibla(c.lat, c.lon).bearingDeg; };
  function onTurn(ev) {
    const iphone = typeof ev.webkitCompassHeading === 'number';
    if (!iphone && (!ev.absolute || typeof ev.alpha !== 'number')) return; // a relative angle says nothing about north
    const north = iphone ? 360 - ev.webkitCompassHeading : ev.alpha;
    const look = headings(north, ev.beta || 0, ev.gamma || 0);
    document.getElementById('qiblaNeedle').style.transform = `rotate(${turnTo(bearing(), look.top)}deg)`;
    if (!stream) return;
    const turn = turnTo(bearing(), look.camera), seen = Math.abs(turn) < FIELD_OF_VIEW / 2;
    const mark = document.getElementById('qiblaMark');
    mark.hidden = !seen;
    mark.style.left = `${50 + (50 * Math.tan(d2r(seen ? turn : 0))) / Math.tan(d2r(FIELD_OF_VIEW / 2))}%`;
    document.getElementById('qiblaTurn').textContent = Math.abs(turn) < 3 ? 'أنت مواجه للقبلة' : `${turn < 0 ? '↶ دُر يسارًا' : '↷ دُر يمينًا'} ${Math.round(Math.abs(turn))}°`;
  }
  window.addEventListener('deviceorientationabsolute', onTurn);
  window.addEventListener('deviceorientation', onTurn);

  document.getElementById('qiblaCameraBtn').addEventListener('click', async (ev) => {
    const button = ev.currentTarget;
    if (stream) {
      stream.getTracks().forEach((t) => t.stop());
      stream = null;
      view.hidden = true;
      button.textContent = 'اعرض القبلة بالكاميرا';
      return;
    }
    try {
      if (typeof DeviceOrientationEvent !== 'undefined' && DeviceOrientationEvent.requestPermission) await DeviceOrientationEvent.requestPermission(); // iPhone asks
      stream = await navigator.mediaDevices.getUserMedia({ video: { facingMode: 'environment' } });
    } catch { info.textContent = 'لا يمكن فتح الكاميرا.'; return; }
    document.getElementById('qiblaVideo').srcObject = stream;
    document.getElementById('qiblaTurn').textContent = 'ارفع الهاتف ولفّ ببطء. إن لم يتغير شيء فليس في الجهاز بوصلة.';
    view.hidden = false;
    button.textContent = 'أغلق الكاميرا';
    navigator.geolocation?.getCurrentPosition((p) => {
      here = { lat: p.coords.latitude, lon: p.coords.longitude };
      info.textContent = `من موقعك: ${bearing()}° من الشمال`;
    }, () => {});
  });

  document.getElementById('zakatCalcBtn').addEventListener('click', () => {
    const price = (id) => parseFloat(document.getElementById(id).value) || 0;
    const goldPrice = price('zGoldPrice'), silverPrice = price('zSilverPrice');
    const silver = document.getElementById('zStd').value === 'silver';
    if ((silver ? silverPrice : goldPrice) <= 0 || (price('zGold') > 0 && goldPrice <= 0)) {
      document.getElementById('zakatResult').textContent = 'اكتب سعر الجرام اليوم للذهب، أو للفضة إن اخترت نصابها.';
      return;
    }
    const res = calculateZakat({
      goldPrice,
      silverPrice,
      cash: parseFloat(document.getElementById('zCash').value || '0'),
      goldGrams: parseFloat(document.getElementById('zGold').value || '0'),
      debts: parseFloat(document.getElementById('zDebt').value || '0'),
      standard: document.getElementById('zStd').value
    });
    document.getElementById('zakatResult').textContent = res.eligible
      ? `صافي الثروة: ${res.netWealth} | النصاب: ${res.nisab} | الزكاة المستحقة: ${res.zakatDue}`
      : `صافي الثروة (${res.netWealth}) أقل من النصاب (${res.nisab}) — لا زكاة.`;
  });

  function renderQada() {
    const q = readQada();
    const labels = { Fajr: 'الفجر', Dhuhr: 'الظهر', Asr: 'العصر', Maghrib: 'المغرب', Isha: 'العشاء' };
    document.getElementById('qadaList').innerHTML = Object.entries(q).map(([k, v]) => `
      <div class="list-item">
        <span>${labels[k]}: <strong>${v}</strong></span>
        <div>
          <button type="button" onclick="window.__qadaOp('${k}', 1)">+</button>
          <button type="button" onclick="window.__qadaOp('${k}', -1)">−</button>
        </div>
      </div>`).join('');
  }
  window.__qadaOp = (k, d) => {
    const q = readQada();
    q[k] = Math.max(0, (q[k] || 0) + d);
    saveQada(q);
    renderQada();
  };

  document.getElementById('cloudPingBtn').addEventListener('click', async () => {
    const base = document.getElementById('cloudUrl').value.replace(/\/+$/, '');
    const box = document.getElementById('cloudStatus');
    try {
      const r = await fetch(`${base}/health`);
      const j = await r.json();
      box.textContent = `متصل: ${j.status} (${j.service || 'halal-cloud'})`;
    } catch (e) {
      box.textContent = `غير متصل بالخادم المحلي (${e.message})`;
    }
  });

  renderPrayerAndQibla();
  renderQada();
}

if (typeof module !== 'undefined' && module.exports) {
  module.exports = { CALC_METHODS, MOBILE_CITIES, calculatePrayerTimes, calculateQibla, calculateZakat, headings, turnTo };
}
