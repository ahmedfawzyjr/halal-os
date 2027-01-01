// Settings panels that show this machine as it is (data: /api/system/info).
// Loaded after app.js, whose escapeHtml and showInsha it uses.
// Changes are made in the native settings app, which halal-settings: links open.

const nativeSettings = { available: false, last: null };

function formatBytes(n) {
  if (!Number.isFinite(n)) return '—';
  const units = ['B', 'KB', 'MB', 'GB', 'TB'];
  let i = 0;
  while (n >= 1000 && i < units.length - 1) { n /= 1000; i++; }
  return `${n.toFixed(i > 1 ? 1 : 0)} ${units[i]}`;
}

/** Opens a page of the system's own settings, or says why it cannot. */
function openNativeSettings(page) {
  if (!nativeSettings.available) {
    showInsha('This opens the system settings on an installed Halal OS. Here it runs as a web page.', 'info');
    return false;
  }
  const link = document.createElement('a');
  link.href = `halal-settings:${page}`;
  link.click();
  return true;
}

const settingsRow = (title, desc, action = '') => `
  <div class="settings-row">
    <div class="settings-row-info">
      <div class="settings-row-title">${escapeHtml(title)}</div>
      <div class="settings-row-desc">${escapeHtml(desc)}</div>
    </div>${action}
  </div>`;
const settingsButton = (page, label) => `<button type="button" class="btn btn-sm" onclick="openNativeSettings('${page}')">${escapeHtml(label)}</button>`;
const settingsGroup = (rows) => `<div class="settings-card-group">${rows}</div>`;
const UNREADABLE = 'Not available here';

function networkPanel(info, speed) {
  const wifi = info.wifi;
  const current = wifi && wifi.find((n) => n.connected);
  const list = !wifi ? '' : wifi.slice(0, 12).map((n) => `
    <div class="net-wifi-item${n.connected ? ' active' : ''}">
      <i class="ti ti-wifi" aria-hidden="true"></i>
      <div style="flex:1"><div style="font-size:12px;font-weight:500">${escapeHtml(n.ssid)}</div>
      <div style="font-size:10px;color:var(--color-text-muted)">${escapeHtml(n.security)} · ${n.signal}%</div></div>
      ${n.connected ? '<span class="tag tag-green" style="font-size:9px">Connected</span>' : ''}
    </div>`).join('');
  const wifiText = !wifi ? UNREADABLE : current ? `Connected to ${current.ssid}` : wifi.length ? 'Not connected' : 'No networks found';
  return settingsGroup(
    settingsRow('Wi-Fi', wifiText, settingsButton('network', 'Networks')) +
    settingsRow('VPN', !info.vpn ? UNREADABLE : info.vpn.length ? `Connected: ${info.vpn.join(', ')}` : 'Not connected. Add an OpenVPN or WireGuard profile under Networks.', settingsButton('network', 'Add VPN')) +
    settingsRow('Proxy', 'Chromium goes through the Safa filter on 127.0.0.1:8888', settingsButton('proxy', 'System proxy')) +
    settingsRow('Secure DNS', 'Chromium looks names up over HTTPS (managed policy)')) +
    (list ? `<div class="settings-card-group" style="padding:14px;display:flex;flex-direction:column;gap:6px">${list}</div>` : '') +
    settingsGroup(
      settingsRow('Traffic now', speed ? `↓ ${formatBytes(speed.rx)}/s   ↑ ${formatBytes(speed.tx)}/s` : info.network ? 'Measuring…' : UNREADABLE) +
      settingsRow('Traffic since start', info.network ? `↓ ${formatBytes(info.network.rx)}   ↑ ${formatBytes(info.network.tx)}` : UNREADABLE) +
      settingsRow('Requests blocked by the filter', info.blocked ? (info.blocked.length >= 100 ? 'More than 100 in the log' : `${info.blocked.length} in the log`) : UNREADABLE));
}

function devicesPanel(info) {
  const bt = info.bluetooth;
  const list = !bt ? '' : bt.map((d) => settingsRow(d.name, d.connected ? 'Connected' : 'Paired or seen, not connected')).join('');
  const screens = `${window.screen.width}×${window.screen.height} at ${Math.round(window.devicePixelRatio * 100)}%` +
    (window.screen.isExtended ? ', more than one screen' : '');
  return settingsGroup(
    settingsRow('Bluetooth', !bt ? UNREADABLE : bt.length ? `${bt.length} known device(s)` : 'No devices yet', settingsButton('bluetooth', 'Pair a device')) + list) +
    settingsGroup(
      settingsRow('Screens', screens, settingsButton('display', 'Arrange')) +
      settingsRow('Touchscreen', navigator.maxTouchPoints > 0 ? `${navigator.maxTouchPoints} touch points` : 'None detected', settingsButton('touchscreen', 'Configure')) +
      settingsRow('Printers', 'Managed by CUPS', settingsButton('printers', 'Manage')));
}

function storagePanel(info) {
  const d = info.disk;
  if (!d) return settingsGroup(settingsRow('System disk', UNREADABLE));
  const used = d.total - d.free, percent = Math.round((used / d.total) * 100);
  return `<div class="settings-card-group" style="padding:14px">
      <div style="font-size:12px;margin-bottom:8px">${formatBytes(used)} used of ${formatBytes(d.total)} · ${escapeHtml(d.filesystem || '')}</div>
      <div role="progressbar" aria-label="Disk used" aria-valuenow="${percent}" aria-valuemin="0" aria-valuemax="100" style="background:rgba(255,255,255,0.07);border-radius:6px;height:14px;overflow:hidden">
        <div style="width:${percent}%;height:100%;background:var(--color-emerald-dark)"></div></div>
    </div>` + settingsGroup(
    settingsRow('Files', 'Open the file manager', settingsButton('files', 'Open')) +
    settingsRow('Trash', 'See or empty deleted files', settingsButton('trash', 'Open')));
}

const aboutRow = (key, value) => `<div class="about-info-row"><span class="about-info-key">${key}</span><span class="about-info-val">${escapeHtml(value || UNREADABLE)}</span></div>`;

function aboutPanel(info) {
  const h = Math.floor(info.uptime / 3600), m = Math.floor((info.uptime % 3600) / 60);
  return aboutRow('Base', info.base) + aboutRow('Kernel', info.kernel) + aboutRow('Architecture', info.arch) +
    aboutRow('CPU', info.cpu) + aboutRow('Memory', `${formatBytes(info.memory.total - info.memory.free)} used of ${formatBytes(info.memory.total)}`) +
    aboutRow('Storage', info.disk && `${formatBytes(info.disk.total)} · ${info.disk.filesystem || ''}`) +
    aboutRow('Computer name', info.hostname) + aboutRow('Uptime', `${h}h ${m}m`);
}

function renderBlockLog(blocked) {
  const text = !blocked ? 'The filtering proxy is not running here, so there is no log.'
    : blocked.length === 0 ? 'Nothing blocked yet.'
    : blocked.map((b) => `[${new Date(b.time * 1000).toLocaleTimeString()}] ${b.category}: ${b.host}`).join('\n');
  for (const id of ['psd-audit-logs', 'settings-audit-logs']) {
    const el = document.getElementById(id);
    if (el) { el.textContent = text; el.style.whiteSpace = 'pre-wrap'; }
  }
}

const PROTECTIONS = {
  firewall: ['Firewall', 'Refuses connections to known trackers and unasked incoming ones', 'sudo systemctl start halal-firewall'],
  filter: ['Safa web filter', 'Chromium goes through it; it refuses trackers and unsuitable sites', 'sudo systemctl start halal-browser-proxy'],
  kernel_module: ['Halal kernel module', 'Drops packets to blocked addresses inside the kernel', 'sudo modprobe lsm_halal'],
  apparmor: ['AppArmor', 'Limits what each confined program can reach', ''],
  secure_boot: ['Secure Boot', 'The computer starts only signed systems. Changed in the firmware settings', ''],
};
let protectionState = null;
function protectionText(name) {
  const on = protectionState && protectionState[name];
  return on === true ? 'On' : on === false ? 'Off' : 'Unknown here';
}
function privacyPanel() {
  const known = Object.keys(PROTECTIONS).filter((k) => typeof protectionState?.[k] === 'boolean');
  const on = known.filter((k) => protectionState[k]).length;
  const set = (id, text) => { const el = document.getElementById(id); if (el) el.textContent = text; };
  set('psd-radial-score', known.length ? `${on}/${known.length}` : '–');
  const radial = document.getElementById('psd-radial-score');
  if (radial) radial.style.background = `radial-gradient(closest-side, #0b211c 79%, transparent 80% 100%), conic-gradient(var(--color-success) ${known.length ? (on / known.length) * 100 : 0}%, rgba(255,255,255,0.15) 0)`;
  set('lbl-psd-score-desc', known.length ? `${on} of ${known.length} protections are on` : 'Shown when Halal OS runs with its own shell server');
  set('lbl-psd-status', protectionState?.firewall ? 'Firewall on' : `Firewall: ${protectionText('firewall').toLowerCase()}`);
  const shield = document.getElementById('top-shield-icon');
  if (shield) shield.className = `ti ${protectionState?.firewall === false ? 'ti-shield-exclamation privacy-shield-indicator danger' : 'ti-shield-check privacy-shield-indicator'}`;
  return settingsGroup(Object.entries(PROTECTIONS).map(([key, [title, desc, fix]]) => settingsRow(title,
    protectionState?.[key] === false && fix ? `${desc}. Turn on: ${fix}` : desc,
    `<span class="tag ${protectionState?.[key] ? 'tag-green' : 'tag-gold'}">${protectionText(key)}</span>`)).join(''));
}

async function refreshSystemPanels() {
  let info = null;
  try {
    const res = await fetch('/api/system/info', { signal: AbortSignal.timeout(6000) });
    if (res.ok) info = await res.json();
  } catch { /* plain web page or desktop app: no system server */ }
  const set = (id, html) => {
    const el = document.getElementById(id);
    if (el && el.innerHTML !== html) el.innerHTML = html;
  };
  protectionState = info && info.protections;
  set('sys-privacy', privacyPanel());
  if (!info) {
    const note = settingsGroup(settingsRow('System data', 'Shown when Halal OS runs with its own shell server.'));
    for (const id of ['sys-network', 'sys-devices', 'sys-storage', 'sys-about']) set(id, note);
    renderBlockLog(null);
    return;
  }
  nativeSettings.available = info.native_settings;
  const last = nativeSettings.last;
  let speed = null;
  if (info.network && last && info.network.at > last.at) {
    const s = (info.network.at - last.at) / 1000;
    speed = { rx: Math.max(0, info.network.rx - last.rx) / s, tx: Math.max(0, info.network.tx - last.tx) / s };
  }
  nativeSettings.last = info.network;
  set('sys-network', networkPanel(info, speed));
  set('sys-devices', devicesPanel(info));
  set('sys-storage', storagePanel(info));
  set('sys-about', aboutPanel(info));
  renderBlockLog(info.blocked);
}

const UPDATES_URL = 'http://127.0.0.1:8084/api/v1/updates/';

async function checkForUpdates() {
  const el = document.getElementById('about-update-status');
  if (!el) return;
  el.textContent = 'Checking…';
  try {
    const res = await fetch(`${UPDATES_URL}check`, { signal: AbortSignal.timeout(20000) });
    const out = await res.json();
    if (!res.ok) el.textContent = `Could not check: ${out.message}`;
    else if (!out.update_available) el.textContent = `Up to date (${out.current_version || out.release.version}).`;
    else el.textContent = `Halal OS ${out.release.version} is ready. Install it with: sudo halal-update`;
  } catch {
    el.textContent = 'The update service is not running here.';
  }
}

if (typeof window !== 'undefined') {
  Object.assign(window, { openNativeSettings, protectionText, refreshSystemPanels, checkForUpdates });
  navigator.getBattery?.().then((battery) => {
    const show = () => {
      const el = document.getElementById('qs-battery');
      // A computer without a battery reports "charging, 100 %, full in 0 s"
      if (el) el.textContent = battery.charging && battery.chargingTime === 0 && battery.level === 1 ? 'On mains power' : `Battery: ${Math.round(battery.level * 100)}%${battery.charging ? ', charging' : ''}`;
    };
    show();
    for (const change of ['levelchange', 'chargingchange', 'chargingtimechange']) battery.addEventListener(change, show);
  }).catch(() => {});
  window.addEventListener('DOMContentLoaded', () => {
    refreshSystemPanels();
    setInterval(() => { if (!document.hidden) refreshSystemPanels(); }, 5000);
  });
}
