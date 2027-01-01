/**
 * ☪ Halal OS — Editions, Mobile Companion PWA & Media Player Test Suite
 */

const assert = require('assert');
const fs = require('fs');
const path = require('path');
const { execFileSync } = require('child_process');

const ROOT = path.resolve(__dirname, '..');
let passed = 0;

function check(name, fn) {
  fn();
  passed++;
  console.log(`  \x1b[32m✔\x1b[0m ${name}`);
}

console.log('\n===============================================================');
console.log('☪ HALAL OS — EDITIONS, MOBILE PWA & PLAYER TEST SUITE');
console.log('===============================================================\n');

check('JS syntax check on mosque.js, mobile/app.js, mobile/sw.js, player/player.js', () => {
  for (const rel of ['editions/mosque/mosque.js', 'mobile/app.js', 'mobile/sw.js', 'player/player.js']) {
    execFileSync(process.execPath, ['--check', path.join(ROOT, rel)], { stdio: 'pipe' });
  }
});

check('Mosque Edition computes real astronomical winter vs summer schedule + Iqama + Hijri', () => {
  const mosque = require(path.join(ROOT, 'editions/mosque/mosque.js'));
  const winter = mosque.computeMosqueSchedule('cairo', new Date(2026, 11, 26));
  const summer = mosque.computeMosqueSchedule('cairo', new Date(2026, 5, 21));
  const wFajr = winter.prayers.find((p) => p.key === 'Fajr');
  const sFajr = summer.prayers.find((p) => p.key === 'Fajr');
  assert.notStrictEqual(wFajr.adhanText, sFajr.adhanText);
  assert.notStrictEqual(wFajr.adhanText, wFajr.iqamaText);
  const hijri = mosque.gregorianToHijriText(new Date(2026, 11, 26));
  assert(hijri.includes('هـ'));
});

check('The phone compass points the right way, flat and upright', () => {
  const { headings, turnTo } = require(path.join(ROOT, 'mobile/app.js'));
  const near = (a, b) => assert(Math.abs(turnTo(a, b)) < 0.01, `${a} is not ${b}`);
  near(headings(0, 0, 0).top, 0);
  near(headings(270, 0, 0).top, 90); // alpha grows to the left, a compass to the right
  near(headings(0, 90, 0).camera, 0); // upright, the camera looks north
  near(headings(270, 90, 0).camera, 90);
  near(headings(180, 60, 0).camera, 180);
  assert.strictEqual(turnTo(10, 350), 20);
  assert.strictEqual(turnTo(350, 10), -20);
});

check('Mobile PWA exposes 12 prayer methods, accurate Qibla & Zakat math', () => {
  const mob = require(path.join(ROOT, 'mobile/app.js'));
  assert.strictEqual(Object.keys(mob.CALC_METHODS).length, 12);
  const w = mob.calculatePrayerTimes(30.0444, 31.2357, 2, new Date(2026, 11, 26), 'egyptian', false);
  const s = mob.calculatePrayerTimes(30.0444, 31.2357, 2, new Date(2026, 5, 21), 'egyptian', false);
  assert.notStrictEqual(w.Fajr, s.Fajr);
  const qLon = mob.calculateQibla(51.5074, -0.1278);
  assert(Math.abs(qLon.bearingDeg - 119.0) < 2.0, `London Qibla=${qLon.bearingDeg}`);
  const qNy = mob.calculateQibla(40.7128, -74.006);
  assert(Math.abs(qNy.bearingDeg - 58.5) < 2.0, `NYC Qibla=${qNy.bearingDeg}`);
  const z = mob.calculateZakat({ cash: 10000, standard: 'gold' });
  assert.strictEqual(z.eligible, true);
  assert.strictEqual(z.zakatDue, 250);
  const zLow = mob.calculateZakat({ cash: 100, standard: 'gold' });
  assert.strictEqual(zLow.eligible, false);
  assert.strictEqual(zLow.zakatDue, 0);
});

check('Mobile manifest.json & service worker are valid', () => {
  const manifest = JSON.parse(fs.readFileSync(path.join(ROOT, 'mobile/manifest.json'), 'utf8'));
  assert.strictEqual(manifest.display, 'standalone');
  assert.strictEqual(manifest.dir, 'rtl');
  assert(Array.isArray(manifest.icons) && manifest.icons.length >= 1);
  const sw = fs.readFileSync(path.join(ROOT, 'mobile/sw.js'), 'utf8');
  assert(sw.includes('PRECACHE_ASSETS') && sw.includes('caches.match'));
});

check('Enterprise & Education policy JSON schemas are valid', () => {
  const ent = JSON.parse(fs.readFileSync(path.join(ROOT, 'editions/enterprise/policy.json'), 'utf8'));
  assert.strictEqual(ent.edition, 'enterprise');
  assert.strictEqual(ent.security_baseline.telemetry_disabled_by_default, true);
  assert.strictEqual(ent.security_baseline.require_mfa, true);
  assert(ent.rbac.admin && ent.rbac.auditor && ent.rbac.employee);

  const edu = JSON.parse(fs.readFileSync(path.join(ROOT, 'editions/education/policy.json'), 'utf8'));
  assert.strictEqual(edu.edition, 'education');
  assert.strictEqual(edu.exam_lock.enabled, true);
  assert(edu.exam_lock.allowed_domains.some((domain) => domain === 'quran.com'));
});

check('Player A-B loop state, speed clamp, and HTML accessibility markers', () => {
  const player = require(path.join(ROOT, 'player/player.js'));
  const loop = new player.ABLoopState();
  loop.setA(10);
  loop.setB(25);
  assert.strictEqual(loop.enabled, true);
  assert.strictEqual(loop.nextTime(20), null);
  assert.strictEqual(loop.nextTime(26), 10);
  loop.clear();
  assert.strictEqual(loop.enabled, false);
  assert.strictEqual(player.clampPlaybackRate(5), 2.0);
  assert.strictEqual(player.clampPlaybackRate(0.1), 0.5);

  const pHtml = fs.readFileSync(path.join(ROOT, 'player/index.html'), 'utf8');
  assert(pHtml.includes('aria-label') && pHtml.includes('aria-live="polite"'));
  const mHtml = fs.readFileSync(path.join(ROOT, 'mobile/index.html'), 'utf8');
  assert(mHtml.includes('role="tablist"') && mHtml.includes('aria-live="polite"') && mHtml.includes('manifest.json'));
});

console.log(`\nSummary: ${passed} passed, 0 failed.\n`);
