// Accessibility and notification settings that act on the Halal OS window.
// Each choice is kept on this computer. What belongs to the whole desktop
// (sticky keys, Orca, pointer speed) opens the system's own settings.

const ACCESS_KEY = 'halal_access';
const ACCESS_DEFAULTS = {
  zoom: 100, contrast: false, colors: 'none', magnifier: false, motion: false, focusRing: false,
  reader: false, scanning: false, scanSeconds: 2, dwell: false, dwellSeconds: 1.2, flash: false, voice: false,
  quiet: false, sound: true,
};
const PRAYER_TITLE = /adhan|prayer|ramadan|أذان|صلاة|رمضان/i;

/** Saved choices over the defaults; anything of the wrong type is ignored. */
function readAccess(text) {
  let saved = {};
  try { saved = JSON.parse(text) || {}; } catch { /* nothing saved yet */ }
  return Object.fromEntries(Object.entries(ACCESS_DEFAULTS).map(([k, v]) => [k, typeof saved[k] === typeof v ? saved[k] : v]));
}

// How each kind of colour blindness sees linear RGB (Machado et al. 2009, full severity)
const COLOR_SIGHT = {
  protanopia: [[0.152286, 1.052583, -0.204868], [0.114503, 0.786281, 0.099216], [-0.003882, -0.048116, 1.051998]],
  deuteranopia: [[0.367322, 0.860646, -0.227968], [0.280085, 0.672501, 0.047413], [-0.01182, 0.04294, 0.968881]],
  tritanopia: [[1.255528, -0.076749, -0.178779], [-0.078411, 0.930809, 0.147602], [0.004733, 0.691367, 0.3039]],
};
/** Matrix that moves the colours a person cannot tell apart into ones they can. */
function colorCorrection(kind) {
  const sight = COLOR_SIGHT[kind];
  const shift = kind === 'tritanopia' ? [[1, 0, 0.7], [0, 1, 0.7], [0, 0, 0]] : [[0, 0, 0], [0.7, 1, 0], [0.7, 0, 1]];
  return [0, 1, 2].map((r) => [0, 1, 2].map((c) => {
    let sum = r === c ? 1 : 0;
    for (let k = 0; k < 3; k++) sum += shift[r][k] * ((k === c ? 1 : 0) - sight[k][c]);
    return sum;
  }));
}

/** What the built-in reader says for an element. */
function spokenText(el) {
  const label = el.getAttribute('aria-label') || (el.labels && el.labels[0] && el.labels[0].innerText.trim())
    || (el.innerText || '').trim() || el.title || el.placeholder || (el.closest && el.closest('.settings-row')?.querySelector('.settings-row-title')?.innerText) || '';
  const role = el.getAttribute('role') || { BUTTON: 'button', A: 'link', SELECT: 'list', TEXTAREA: 'text box' }[el.tagName]
    || (el.tagName === 'INPUT' ? { checkbox: 'switch', range: 'slider' }[el.type] || 'text box' : '');
  const state = el.type === 'checkbox' ? (el.checked ? 'on' : 'off') : el.getAttribute('aria-pressed') === 'true' ? 'on' : el.type === 'password' ? '' : el.value && role !== 'button' ? el.value : '';
  return [label.slice(0, 300), role, state].filter(Boolean).join(', ');
}

let access = { ...ACCESS_DEFAULTS };
const notificationHistory = [];

/** Called for every notification: keeps it in the list and says whether to show it. */
function notificationAllowed(title) {
  notificationHistory.unshift({ title: String(title), at: new Date() });
  notificationHistory.length = Math.min(notificationHistory.length, 30);
  const show = !access.quiet || PRAYER_TITLE.test(title);
  if (typeof document !== 'undefined') {
    renderNotifications();
    if (show && access.flash) flashScreen();
  }
  return show;
}

function flashScreen() {
  const flash = document.createElement('div');
  flash.className = 'access-flash';
  document.body.appendChild(flash);
  setTimeout(() => flash.remove(), 900);
}

// --- speech -----------------------------------------------------------------
function speak(text) {
  if (!text || !('speechSynthesis' in window)) return false;
  speechSynthesis.cancel();
  const words = new SpeechSynthesisUtterance(text);
  words.lang = /[\u0600-\u06ff]/.test(text) ? 'ar' : document.documentElement.lang || 'en';
  speechSynthesis.speak(words);
  return speechSynthesis.getVoices().length > 0;
}
function testReader() {
  if (!speak('Assalamu alaikum. The reader works.')) showInsha('No voice is installed. On Halal OS it comes from the espeak-ng package.', 'warning');
}

// --- pointer: magnifier and clicking by resting -----------------------------
const pointer = { x: 0, y: 0, timer: null, ring: null };
function onPointerMove(e) {
  const moved = Math.hypot(e.clientX - pointer.x, e.clientY - pointer.y);
  if (access.magnifier) {
    const desk = document.getElementById('desktop-shell');
    desk.style.transformOrigin = `${(e.clientX / innerWidth) * 100}% ${(e.clientY / innerHeight) * 100}%`;
  }
  if (!access.dwell || moved < 8) return;
  pointer.x = e.clientX; pointer.y = e.clientY;
  stopDwell();
  const target = document.elementFromPoint(pointer.x, pointer.y);
  if (!target || !target.closest(CLICKABLE)) return;
  pointer.ring = document.createElement('div');
  pointer.ring.className = 'access-dwell';
  pointer.ring.style.cssText = `left:${pointer.x}px;top:${pointer.y}px;animation-duration:${access.dwellSeconds}s`;
  document.body.appendChild(pointer.ring);
  pointer.timer = setTimeout(() => {
    stopDwell();
    const hit = document.elementFromPoint(pointer.x, pointer.y)?.closest(CLICKABLE);
    if (hit) { hit.focus(); hit.click(); }
  }, access.dwellSeconds * 1000);
}
function stopDwell() {
  clearTimeout(pointer.timer);
  pointer.ring?.remove();
  pointer.ring = null;
}

// --- one-switch scanning ----------------------------------------------------
const CLICKABLE = 'button, a[href], input, select, textarea, [role="button"], [onclick], [tabindex="0"]';
const isShown = (el) => !el.disabled && el.getClientRects().length > 0 && getComputedStyle(el).visibility !== 'hidden';
const scan = { timer: null, regions: [], region: null, items: [], at: -1 };

function scanRegions() {
  const windows = [...document.querySelectorAll('.os-window.active')].filter(isShown).sort((a, b) => (b.style.zIndex || 0) - (a.style.zIndex || 0));
  return [...document.querySelectorAll('#bismillah-menu.active'), ...windows, ...document.querySelectorAll('.hifz-panel, .amal-bar')].filter(isShown);
}
function scanStep() {
  let list = scan.region ? scan.items : scanRegions();
  scan.at++;
  if (scan.region && (scan.at >= list.length || !isShown(scan.region))) { scan.region = null; scan.at = 0; list = scanRegions(); }
  if (!list.length) return;
  scan.at %= list.length;
  document.querySelector('.access-scan')?.classList.remove('access-scan');
  const el = list[scan.at];
  el.classList.add('access-scan');
  el.scrollIntoView({ block: 'nearest' });
  if (access.reader) speak(spokenText(el).split('\n')[0]);
}
function scanSelect() {
  const el = document.querySelector('.access-scan');
  if (!el) return;
  if (scan.region) { el.focus(); el.click(); scan.region = null; } else {
    scan.region = el;
    scan.items = [...el.querySelectorAll(CLICKABLE)].filter(isShown);
  }
  scan.at = -1;
  startScan();
}
function startScan() {
  clearInterval(scan.timer);
  document.querySelector('.access-scan')?.classList.remove('access-scan');
  scan.timer = null;
  if (!access.scanning) return;
  scanStep();
  scan.timer = setInterval(scanStep, access.scanSeconds * 1000);
}

// --- control by voice -------------------------------------------------------
const SPOKEN_ACTIONS = [
  [/^(scroll|go|page) down$|^(انزل|لتحت|تحت)/, () => scrollTopWindow(1)],
  [/^(scroll|go|page) up$|^(اطلع|ارفع|لفوق|فوق)/, () => scrollTopWindow(-1)],
  [/^close( the)?( window)?$|^(اغلق|اقفل)( النافذه)?$/, () => { const w = topWindow(); if (w) closeWindow(w.id); }],
  [/^(show )?numbers$|^(اظهر |اعرض )?(ال)?ارقام$/, () => showNumbers()],
  [/^(hide numbers|cancel)$|^(اخف الارقام|الغاء)$/, () => hideNumbers()],
  [/^(stop listening|voice off)$|^(توقف عن الاستماع|اوقف الصوت)$/, () => setAccess('voice', false)],
];
const SPOKEN_CHOICE = /^(?:click|press|tap|choose|select|open|number|اضغط(?: علي)?|اختر|افتح|رقم)\s+/;
const SPOKEN_TEXT = /^(?:type|write|اكتب)\s+/i;
const NUMBER_WORDS = { one: 1, two: 2, three: 3, four: 4, five: 5, six: 6, seven: 7, eight: 8, nine: 9, ten: 10, واحد: 1, اثنين: 2, اثنان: 2, ثلاثه: 3, اربعه: 4, خمسه: 5, سته: 6, سبعه: 7, ثمانيه: 8, تسعه: 9, عشره: 10 };

/** Spoken and written words in one form: no case, marks, hamza or Arabic digits. */
function plainWords(text) {
  return text.toLowerCase().replace(/[\u064b-\u065f\u0670\u0640]/g, '').replace(/[أإآٱ]/g, 'ا').replace(/ة/g, 'ه').replace(/ى/g, 'ي')
    .replace(/[٠-٩]/g, (d) => d.charCodeAt(0) - 0x660).replace(/[^\p{L}\p{N}\s]/gu, ' ').replace(/\s+/g, ' ').trim();
}
const topWindow = () => [...document.querySelectorAll('.os-window.active')].filter(isShown).sort((a, b) => (b.style.zIndex || 0) - (a.style.zIndex || 0))[0];
function scrollTopWindow(way) {
  const inside = [...(topWindow()?.querySelectorAll('*') || [])].find((el) => el.scrollHeight > el.clientHeight + 4 && /auto|scroll/.test(getComputedStyle(el).overflowY));
  inside?.scrollBy({ top: way * inside.clientHeight * 0.8 });
}
/** What can be chosen now: the front window, then the dock and the launcher. */
function spokenTargets() {
  return [document.querySelector('#bismillah-menu.active'), topWindow(), document.querySelector('.amal-bar')].filter(Boolean)
    .flatMap((area) => [...area.querySelectorAll(CLICKABLE)]).filter(isShown);
}
let numbered = [];
function hideNumbers() { numbered = []; document.querySelectorAll('.access-number').forEach((n) => n.remove()); }
function showNumbers() {
  hideNumbers();
  numbered = spokenTargets().filter((el) => { const r = el.getBoundingClientRect(); return r.bottom > 0 && r.top < innerHeight; });
  numbered.forEach((el, i) => {
    const mark = document.createElement('span'), box = el.getBoundingClientRect();
    mark.className = 'access-number';
    mark.textContent = i + 1;
    mark.style.cssText = `left:${Math.max(0, box.left)}px;top:${Math.max(0, box.top)}px`;
    document.body.append(mark);
  });
}
function useTarget(el) { hideNumbers(); el.focus(); if (!/^(text|search|email|url|password|number|date|time)$/.test(el.type) && el.tagName !== 'TEXTAREA') el.click(); }

/** Does what was said, when it names something on the screen. Says whether it did. */
function voiceCommand(heard) {
  const field = document.activeElement;
  if (SPOKEN_TEXT.test(heard) && (field.tagName === 'TEXTAREA' || (field.tagName === 'INPUT' && field.type !== 'checkbox'))) {
    field.setRangeText(heard.replace(SPOKEN_TEXT, '').replace(/[.؟?]$/, ''), field.selectionStart ?? 0, field.selectionEnd ?? 0, 'end');
    field.dispatchEvent(new Event('input', { bubbles: true }));
    return true;
  }
  const said = plainWords(heard);
  const action = SPOKEN_ACTIONS.find(([pattern]) => pattern.test(said));
  if (action) { action[1](); return true; }
  const wanted = said.replace(SPOKEN_CHOICE, '');
  const number = NUMBER_WORDS[wanted] || Number(wanted);
  if (numbered.length && number) { if (numbered[number - 1]) useTarget(numbered[number - 1]); return true; }
  if (!wanted || wanted === said) return false; // a name alone could be a question to Amina
  const named = spokenTargets().map((el) => [el, plainWords([el.getAttribute('aria-label'), el.innerText, el.title, spokenText(el)].filter(Boolean).join(' '))]);
  const hit = named.find(([, name]) => name === wanted) || named.find(([, name]) => name.includes(wanted));
  if (hit) useTarget(hit[0]);
  return Boolean(hit);
}

const listening = { stream: null, context: null };
function stopListening() {
  listening.stream?.getTracks().forEach((t) => t.stop());
  listening.context?.close();
  listening.stream = listening.context = null;
  document.getElementById('access-listening')?.remove();
}
/** Records each phrase until a short silence. The sound goes only to the service on this computer. */
async function startListening() {
  stopListening();
  if (!access.voice) return;
  try { listening.stream = await navigator.mediaDevices.getUserMedia({ audio: true }); } catch {
    setAccess('voice', false);
    showInsha('The microphone is not available.', 'danger');
    return;
  }
  const stream = listening.stream, context = (listening.context = new AudioContext());
  const meter = context.createAnalyser(), wave = new Float32Array(meter.fftSize);
  context.createMediaStreamSource(stream).connect(meter);
  const badge = document.createElement('div');
  badge.id = 'access-listening';
  badge.setAttribute('role', 'status');
  badge.textContent = 'Listening. Say “show numbers”, “click …” or “scroll down”';
  document.body.append(badge);
  let recorder = null, parts = [], loud = 0, began = 0, floor = 0.01;
  const hear = async (sound) => {
    try {
      const { text } = await aiApi('POST', '/voice/transcribe', { audio: b64(await aminaWav(sound)) });
      if (!access.voice || !text.trim()) return;
      badge.textContent = `“${text.trim()}”`;
      if (!voiceCommand(text.trim())) badge.textContent += ' — not on the screen';
    } catch (e) { badge.textContent = e.message; }
  };
  const check = () => {
    if (listening.stream !== stream) { if (recorder?.state === 'recording') { recorder.onstop = null; recorder.stop(); } return; }
    meter.getFloatTimeDomainData(wave);
    const level = Math.sqrt(wave.reduce((sum, v) => sum + v * v, 0) / wave.length), now = performance.now();
    if (level > Math.max(0.01, floor * 3)) {
      loud = now;
      if (!recorder) {
        began = now; parts = [];
        recorder = new MediaRecorder(stream);
        recorder.ondataavailable = (e) => parts.push(e.data);
        recorder.onstop = () => { const sound = new Blob(parts, { type: recorder.mimeType }); recorder = null; hear(sound); };
        recorder.start();
      }
    } else floor = floor * 0.95 + level * 0.05;
    if (recorder?.state === 'recording' && (now - loud > 700 || now - began > 10000)) recorder.stop();
    setTimeout(check, 50);
  };
  check();
}

// --- apply, save, show ------------------------------------------------------
function applyAccess() {
  const root = document.documentElement;
  document.body.classList.toggle('high-contrast', access.contrast);
  document.body.classList.toggle('access-still', access.motion);
  document.body.classList.toggle('access-focus', access.focusRing || access.scanning);
  root.style.setProperty('--access-zoom', access.zoom / 100);
  const desk = document.getElementById('desktop-shell');
  desk.style.transform = access.magnifier ? 'scale(2)' : '';
  let filter = 'none';
  if (access.colors === 'achromatopsia') filter = 'grayscale(1)';
  else if (COLOR_SIGHT[access.colors]) {
    const m = colorCorrection(access.colors);
    document.getElementById('access-matrix').setAttribute('values', `${m.map((r) => `${r.map((v) => v.toFixed(4)).join(' ')} 0 0`).join(' ')} 0 0 0 1 0`);
    filter = 'url(#access-colors)';
  }
  desk.style.filter = filter;
  const quick = document.getElementById('qs-contrast');
  quick?.classList.toggle('active', access.contrast);
  quick?.setAttribute('aria-pressed', String(access.contrast));
  if (!access.dwell) stopDwell();
}
function setAccess(name, value) {
  access[name] = value;
  localStorage.setItem(ACCESS_KEY, JSON.stringify(access));
  applyAccess();
  if (name.startsWith('scan')) startScan();
  if (name === 'voice') startListening();
  if (name === 'reader') value ? testReader() : speechSynthesis?.cancel();
  renderAccess();
  renderNotifications();
}
const toggleHighContrastMode = () => setAccess('contrast', !access.contrast);
const cycleUiFontScale = () => setAccess('zoom', access.zoom >= 150 ? 100 : access.zoom + 10);

const accessSwitch = (name, title, desc) => settingsRow(title, desc, `
  <label class="halal-switch"><input type="checkbox" id="access-${name}" aria-label="${title}"${access[name] ? ' checked' : ''} onchange="setAccess('${name}', this.checked)"><span class="switch-slider"></span></label>`);
const accessSlider = (name, title, desc, min, max, step, unit) => settingsRow(title, `${desc} (${access[name]}${unit})`, `
  <input type="range" class="hdk-slider" id="access-${name}" aria-label="${title}" min="${min}" max="${max}" step="${step}" value="${access[name]}" onchange="setAccess('${name}', Number(this.value))" style="width:120px">`);

/** Redraws a panel and keeps the keyboard focus where it was. */
function drawPanel(id, html) {
  const el = document.getElementById(id);
  if (!el) return;
  const focused = el.contains(document.activeElement) ? document.activeElement.id : '';
  el.innerHTML = html;
  if (focused) document.getElementById(focused)?.focus();
}
function renderAccess() {
  const sights = { none: 'Off', protanopia: 'Protanopia (red)', deuteranopia: 'Deuteranopia (green)', tritanopia: 'Tritanopia (blue)', achromatopsia: 'No colours' };
  drawPanel('access-panel',
    settingsGroup(
      accessSlider('zoom', 'Size of window contents', 'Larger text and controls', 80, 200, 10, '%') +
      accessSwitch('contrast', 'High contrast', 'Black background, white text, yellow borders') +
      settingsRow('Colour blindness', 'Shifts colours that look alike apart', `<select id="access-colors" aria-label="Colour blindness" class="access-select" onchange="setAccess('colors', this.value)">${Object.entries(sights).map(([k, v]) => `<option value="${k}"${access.colors === k ? ' selected' : ''}>${v}</option>`).join('')}</select>`) +
      accessSwitch('magnifier', 'Magnifier', 'Twice as large around the pointer. Ctrl+Alt+M turns it on and off') +
      accessSwitch('motion', 'Less motion', 'No animations') +
      accessSwitch('focusRing', 'Strong focus frame', 'A thick frame around what the keyboard is on')) +
    settingsGroup(
      accessSwitch('reader', 'Read aloud', 'Speaks what has the focus and new messages') +
      settingsRow('Voice', 'Speaks one sentence', '<button type="button" class="btn btn-sm" id="access-test" onclick="testReader()">Test</button>') +
      accessSwitch('flash', 'Flash for notifications', 'For people who do not hear the sound')) +
    settingsGroup(
      accessSwitch('scanning', 'One-switch control', 'A frame moves over the screen; Space, Enter or a click anywhere chooses. Escape ends it') +
      accessSlider('scanSeconds', 'Time on each item', 'How long the frame waits', 0.5, 5, 0.5, ' s') +
      accessSwitch('voice', 'Control by voice', 'Say “show numbers” and a number, “click” and a name, “scroll down”, “type …” or “close”. Works in Arabic and English, on this computer only') +
      accessSwitch('dwell', 'Click by resting', 'Clicks where the pointer rests. Works with head and eye trackers that move the pointer') +
      accessSlider('dwellSeconds', 'Rest before a click', 'How long the pointer stays still', 0.5, 4, 0.1, ' s')) +
    settingsGroup(settingsRow('Whole desktop', 'Orca screen reader, sticky keys, mouse keys and pointer speed', settingsButton('accessibility', 'System settings')) +
      settingsRow('Keyboard on the screen', 'Types by touch or pointer in every app', settingsButton('screen-keyboard', 'Open'))));
}
function renderNotifications() {
  const list = notificationHistory.map((n) => settingsRow(n.title, n.at.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' }))).join('');
  drawPanel('notifications-panel',
    settingsGroup(
      accessSwitch('quiet', 'Do not disturb', 'Only prayer notifications appear') +
      accessSwitch('sound', 'Sound', 'Plays a short tone') +
      accessSwitch('flash', 'Flash', 'Lights the edge of the screen').replace('access-flash', 'notifications-flash') +
      settingsRow('Other apps', 'Notifications of installed apps', settingsButton('notifications', 'System settings'))) +
    `<h3 class="settings-section-title">Since you opened Halal OS</h3>${settingsGroup(list || settingsRow('Nothing yet', 'Hidden notifications are listed here too'))}`);
}

if (typeof window !== 'undefined') {
  Object.assign(window, { voiceCommand, setAccess, testReader, toggleHighContrastMode, cycleUiFontScale });
  access = readAccess(localStorage.getItem(ACCESS_KEY));
  document.body.insertAdjacentHTML('beforeend', '<svg width="0" height="0" style="position:absolute" aria-hidden="true"><filter id="access-colors"><feColorMatrix id="access-matrix" type="matrix"/></filter></svg>');
  applyAccess();
  renderAccess();
  renderNotifications();
  startScan();
  startListening();

  document.addEventListener('pointermove', onPointerMove);
  document.addEventListener('focusin', (e) => { if (access.reader && !access.scanning) speak(spokenText(e.target)); });
  document.addEventListener('keydown', (e) => {
    if (e.ctrlKey && e.altKey && e.key.toLowerCase() === 'm') { e.preventDefault(); setAccess('magnifier', !access.magnifier); }
    if (access.scanning && e.key === 'Escape') setAccess('scanning', false);
    if (access.scanning && (e.key === ' ' || e.key === 'Enter') && !/^(INPUT|TEXTAREA)$/.test(e.target.tagName)) {
      e.preventDefault(); e.stopImmediatePropagation(); scanSelect();
    }
  }, true);
  document.addEventListener('click', (e) => {
    if (access.scanning && e.isTrusted) { e.preventDefault(); e.stopImmediatePropagation(); scanSelect(); }
  }, true);
  new MutationObserver((changes) => {
    if (access.reader) for (const c of changes) for (const n of c.addedNodes) if (n.innerText) speak(n.querySelector?.('.toast-content')?.innerText || n.innerText);
  }).observe(document.getElementById('notification-container'), { childList: true });
}
if (typeof module !== 'undefined') module.exports = { readAccess, colorCorrection, ACCESS_DEFAULTS };
