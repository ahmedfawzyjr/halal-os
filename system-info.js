/**
 * Real state of this machine for the desktop shell (read only).
 * Fields that cannot be read here are null, so the page can say so.
 */
const fs = require('fs');
const os = require('os');
const { execFile } = require('child_process');

const BLOCK_LOG = process.env.HALAL_BLOCK_LOG || '/var/lib/halal-os/browser/blocked.jsonl';
const BLOCK_LOG_TAIL = 64 * 1024;

const read = (file) => {
  try { return fs.readFileSync(file, 'utf8'); } catch { return null; }
};

const run = (command, args) => new Promise((resolve) => {
  execFile(command, args, { timeout: 4000, env: { ...process.env, LC_ALL: 'C' } }, (err, out) => resolve(err ? null : out));
});

// nmcli -t separates fields with ":" and writes a real colon as "\:"
const nmcliFields = (line) => line.match(/(?:\\.|[^:\\])*(?::|$)/g).map((f) => f.replace(/:$/, '').replace(/\\(.)/g, '$1'));

function parseWifi(out) {
  if (out === null) return null;
  const best = new Map();
  for (const line of out.split('\n').filter(Boolean)) {
    const [inUse, ssid, signal, security] = nmcliFields(line);
    const net = { ssid, signal: Number(signal), security: security || 'Open', connected: inUse === '*' };
    const seen = best.get(ssid);
    if (ssid && (!seen || net.connected || (!seen.connected && net.signal > seen.signal))) best.set(ssid, net);
  }
  return [...best.values()].sort((a, b) => b.connected - a.connected || b.signal - a.signal);
}

function parseBluetooth(all, connected) {
  if (all === null) return null;
  const devices = (text) => [...(text || '').matchAll(/^Device (\S+) (.+)$/gm)].map(([, address, name]) => ({ address, name }));
  const on = new Set(devices(connected).map((d) => d.address));
  return devices(all).map((d) => ({ ...d, connected: on.has(d.address) }));
}

function networkBytes() {
  const text = read('/proc/net/dev');
  if (!text) return null;
  let rx = 0, tx = 0;
  for (const line of text.split('\n').slice(2)) {
    const [name, rest] = line.split(':');
    if (!rest || name.trim() === 'lo') continue;
    const n = rest.trim().split(/\s+/).map(Number);
    rx += n[0];
    tx += n[8];
  }
  return { rx, tx, at: Date.now() };
}

function disk() {
  try {
    const s = fs.statfsSync('/');
    const line = (read('/proc/mounts') || '').split('\n').map((l) => l.split(' ')).find((m) => m[1] === '/');
    return { total: s.blocks * s.bsize, free: s.bavail * s.bsize, filesystem: line ? line[2] : null };
  } catch {
    return null;
  }
}

/** The newest hosts the filtering proxy refused. */
function blocked() {
  try {
    const fd = fs.openSync(BLOCK_LOG, 'r');
    try {
      const size = fs.fstatSync(fd).size;
      const start = Math.max(0, size - BLOCK_LOG_TAIL);
      const buf = Buffer.alloc(size - start);
      fs.readSync(fd, buf, 0, buf.length, start);
      const lines = buf.toString('utf8').split('\n');
      if (start > 0) lines.shift();
      return lines.filter(Boolean).flatMap((l) => {
        try {
          const d = JSON.parse(l);
          return [{ host: d.url, category: d.category, time: d.timestamp_unix }];
        } catch { return []; }
      }).reverse().slice(0, 100);
    } finally {
      fs.closeSync(fd);
    }
  } catch {
    return null;
  }
}

/** What protects this machine now. null: cannot be told from here. */
async function protections() {
  const active = async (unit) => { const out = await run('systemctl', ['show', '--value', '--property=ActiveState', unit]); return out === null ? null : out.trim() === 'active'; };
  const [firewall, filter] = await Promise.all([active('halal-firewall'), active('halal-browser-proxy')]);
  const linux = process.platform === 'linux';
  const secureBoot = () => {
    try {
      const dir = '/sys/firmware/efi/efivars';
      const name = fs.readdirSync(dir).find((f) => f.startsWith('SecureBoot-'));
      return name ? fs.readFileSync(`${dir}/${name}`)[4] === 1 : false;
    } catch { return linux && !fs.existsSync('/sys/firmware/efi') ? false : null; }
  };
  return {
    firewall, filter,
    kernel_module: linux ? fs.existsSync('/sys/module/lsm_halal') : null,
    apparmor: linux ? (read('/sys/module/apparmor/parameters/enabled') || 'N').trim() === 'Y' : null,
    secure_boot: secureBoot(),
  };
}

async function systemInfo() {
  const release = read('/etc/os-release') || '';
  const [wifi, btAll, btOn, vpn, protection] = await Promise.all([
    run('nmcli', ['-t', '-f', 'IN-USE,SSID,SIGNAL,SECURITY', 'device', 'wifi', 'list', '--rescan', 'no']),
    run('bluetoothctl', ['devices']),
    run('bluetoothctl', ['devices', 'Connected']),
    run('nmcli', ['-t', '-f', 'NAME,TYPE', 'connection', 'show', '--active']),
    protections(),
  ]);
  return {
    base: (release.match(/^PRETTY_NAME="?([^"\n]+)/m) || [])[1] || os.type(),
    kernel: os.release(),
    arch: os.arch(),
    cpu: os.cpus().length ? `${os.cpus()[0].model.trim()} (${os.cpus().length} threads)` : null,
    memory: { total: os.totalmem(), free: os.freemem() },
    uptime: Math.floor(os.uptime()),
    hostname: os.hostname(),
    disk: disk(),
    network: networkBytes(),
    wifi: parseWifi(wifi),
    bluetooth: parseBluetooth(btAll, btOn),
    vpn: vpn === null ? null : vpn.split('\n').filter(Boolean).map(nmcliFields).filter(([, type]) => type === 'vpn' || type === 'wireguard').map(([name]) => name),
    native_settings: fs.existsSync('/usr/local/bin/halal-settings'),
    blocked: blocked(),
    protections: protection,
  };
}

module.exports = { systemInfo, parseWifi, parseBluetooth };
