/**
 * ☪ Halal OS — Wave 4 OS Overlays, Kernel Hardening, CI & Developer SDK Test Suite
 */

const assert = require('assert');
const fs = require('fs');
const os = require('os');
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
console.log('☪ HALAL OS — OS OVERLAYS, KERNEL, CI & SDK TEST SUITE');
console.log('===============================================================\n');

check('Kernel Kconfig fragment & sysctl hardening rules exist and are complete', () => {
  const kfrag = fs.readFileSync(path.join(ROOT, 'kernel/halal-kernel-config.fragment'), 'utf8');
  assert(kfrag.includes('CONFIG_SECURITY_HALAL=y'));
  assert(kfrag.includes('CONFIG_SECCOMP_FILTER=y'));
  assert(kfrag.includes('CONFIG_HARDENED_USERCOPY=y'));
  assert(kfrag.includes('CONFIG_BTRFS_FS=y'));

  const sysctl = fs.readFileSync(path.join(ROOT, 'kernel/99-halal-hardening.sysctl.conf'), 'utf8');
  assert(sysctl.includes('kernel.kptr_restrict = 2'));
  assert(sysctl.includes('kernel.yama.ptrace_scope = 2'));
  assert(sysctl.includes('kernel.unprivileged_bpf_disabled = 1'));
  assert(sysctl.includes('net.ipv4.tcp_syncookies = 1'));
});

check('Btrfs + LUKS2 Argon2id provisioner enforces safe --dry-run default', () => {
  const sh = fs.readFileSync(path.join(ROOT, 'filesystems/btrfs/setup_btrfs_luks.sh'), 'utf8');
  assert(sh.includes('MODE="dry-run"'));
  assert(sh.includes('luks2') && sh.includes('argon2id'));
  assert(sh.includes('compress=zstd:3'));
  assert(sh.includes('@snapshots'));
});

check('Plasma colours, kdeglobals, the Today widget and the lock screen are valid', () => {
  const colors = fs.readFileSync(path.join(ROOT, 'desktop/plasma/halal-emerald.colors'), 'utf8');
  assert(colors.includes('ColorScheme=HalalEmerald'));
  const kdeglobals = fs.readFileSync(path.join(ROOT, 'desktop/plasma/kdeglobals'), 'utf8');
  assert(kdeglobals.includes('TelemetryLevel=0') && kdeglobals.includes('WaylandSession=true'));
  for (const [name, kind] of [['org.halalos.today', 'Plasma/Applet'], ['org.halalos.prayerwall', 'Plasma/Wallpaper']]) {
    const meta = JSON.parse(fs.readFileSync(path.join(ROOT, 'desktop/plasma', name, 'metadata.json'), 'utf8'));
    assert.strictEqual(meta.KPlugin.Id, name);
    assert.strictEqual(meta.KPackageStructure, kind);
    assert(!meta['X-Plasma-API-Minimum-Version'], 'Debian bookworm has Plasma 5');
    assert(fs.readFileSync(path.join(ROOT, 'desktop/plasma', name, 'contents/ui/main.qml'), 'utf8').includes('127.0.0.1:8088/api/v1/today'));
  }
});

check('Chromium managed policy enforces DoH, HTTPS-Only, Safa proxy & zero telemetry', () => {
  const pol = JSON.parse(fs.readFileSync(path.join(ROOT, 'browser/chromium-policy/halal_managed_policies.json'), 'utf8'));
  assert.strictEqual(pol.HttpsOnlyMode, 'force_enabled');
  assert.strictEqual(pol.MetricsReportingEnabled, false);
  assert.strictEqual(pol.SyncDisabled, true);
  assert(pol.ProxySettings.ProxyServer.includes('127.0.0.1:8888'));
  assert(Array.isArray(pol.URLBlocklist) && pol.URLBlocklist.length >= 4);
});

check('halal-microservices.service & upgraded build_iso.sh + build-iso.yml have zero fake fallbacks', () => {
  const svc = fs.readFileSync(path.join(ROOT, 'infrastructure/services/halal-microservices.service'), 'utf8');
  assert(svc.includes('[Unit]') && svc.includes('[Service]') && svc.includes('NoNewPrivileges=true'));

  const isoSh = fs.readFileSync(path.join(ROOT, 'infrastructure/build_iso.sh'), 'utf8');
  assert(isoSh.includes('halal-runtime') && isoSh.includes('halal-microservices'));

  const wf = fs.readFileSync(path.join(ROOT, '.github/workflows/build-iso.yml'), 'utf8');
  assert(wf.includes('compile-kernel-lsm') && wf.includes('qemu_boot_test.sh') && wf.includes('qemu_desktop_test.py'));
  assert(!wf.includes('verified in simulation'));
});

check('docker-compose publishes ports on loopback only and has no default passwords', () => {
  const compose = fs.readFileSync(path.join(ROOT, 'cloud/docker-compose.yml'), 'utf8');
  const ports = [...compose.matchAll(/^ +- "([^"]*:\d+)"$/gm)].map((m) => m[1]);
  assert.strictEqual(ports.length, 5);
  assert.deepStrictEqual(ports.filter((p) => !p.startsWith('127.0.0.1:')), []);
  const passwords = [...compose.matchAll(/PASSWORD: (.*)$/gm)].map((m) => m[1]);
  assert.strictEqual(passwords.length, 3);
  assert(passwords.every((p) => /^\$\{\w+:\?/.test(p)), 'compose refuses to start without a password');
});

check('Halal Developer SDK CLI init -> validate -> submission works end-to-end', () => {
  const py = process.platform === 'win32' ? 'python' : 'python3';
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'halal-sdk-test-'));
  try {
    const appDir = path.join(tmp, 'my-halal-app');
    const sdkPy = path.join(ROOT, 'sdk/halal_sdk.py');
    execFileSync(py, [sdkPy, 'init', appDir, '--id', 'org.halalos.demo', '--name', 'Demo App'], { stdio: 'pipe' });
    const val = JSON.parse(execFileSync(py, [sdkPy, 'validate', appDir], { encoding: 'utf8' }));
    assert.strictEqual(val.valid, true);
    const sub = JSON.parse(execFileSync(py, [sdkPy, 'submission', appDir], { encoding: 'utf8' }));
    assert.strictEqual(sub.slug, 'org-halalos-demo');
    assert.strictEqual(sub.hash.length, 64);
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
});

check('Kernel dual-mode LSM, patch & build_halal_kernel.sh are valid', () => {
  const lsm = fs.readFileSync(path.join(ROOT, 'kernel/lsm_halal.c'), 'utf8');
  assert(lsm.includes('#ifdef MODULE') && lsm.includes('MODULE_LICENSE("GPL")') && lsm.includes('nf_register_net_hooks'));
  const patch = fs.readFileSync(path.join(ROOT, 'kernel/patches/0001-halal-lsm-integration.patch'), 'utf8');
  assert(patch.includes('CONFIG_SECURITY_HALAL') && patch.includes('security/halal/Kconfig'));
  const kbuild = fs.readFileSync(path.join(ROOT, 'kernel/build_halal_kernel.sh'), 'utf8');
  assert(kbuild.includes('MODE="dry-run"') && kbuild.includes('bindeb-pkg'));
});

check('KDE Plasma 6 kwinrc, Look-and-Feel theme & .deb packager are valid', () => {
  const kwinrc = fs.readFileSync(path.join(ROOT, 'desktop/plasma/kwinrc'), 'utf8');
  assert(kwinrc.includes('[Wayland]') && kwinrc.includes('OpenGL'));
  const lnf = JSON.parse(fs.readFileSync(path.join(ROOT, 'desktop/plasma/look-and-feel/org.halalos.emerald.desktop/metadata.json'), 'utf8'));
  assert.strictEqual(lnf.KPackageStructure, 'Plasma/LookAndFeel');
  const debSh = fs.readFileSync(path.join(ROOT, 'desktop/plasma/build_plasma_deb.sh'), 'utf8');
  assert(debSh.includes('dpkg-deb --build') && debSh.includes('halal-desktop-plasma'));
});

check('Chromium GN args and builder script are valid; the Safa extension is signed on each computer', () => {
  const gn = fs.readFileSync(path.join(ROOT, 'browser/chromium-build/args.gn'), 'utf8');
  assert(gn.includes('enable_reporting = false') && gn.includes('enable_rlz = false') && gn.includes('ozone_platform_wayland = true'));
  const cbuild = fs.readFileSync(path.join(ROOT, 'browser/chromium-build/build_halal_chromium.sh'), 'utf8');
  assert(cbuild.includes('MODE="dry-run"') && cbuild.includes('gn gen out/Halal'));
  const policy = JSON.parse(fs.readFileSync(path.join(ROOT, 'browser/chromium-policy/halal_managed_policies.json'), 'utf8'));
  assert.deepStrictEqual(policy.ExtensionInstallBlocklist, ['*']);
  // Each computer signs the extension with its own key and keeps that key, and so the id, when it changes
  const work = fs.mkdtempSync(path.join(require('os').tmpdir(), 'safa-'));
  const extension = path.join(work, 'extension');
  fs.cpSync(path.join(ROOT, 'browser/extension'), extension, { recursive: true });
  const setup = () => require('child_process').execFileSync('python3', [path.join(ROOT, 'infrastructure/iso_root/usr/local/bin/halal-browser-setup'),
    '--source', extension, '--state', path.join(work, 's'), '--policy', path.join(work, 'p/p.json'), '--env', path.join(work, 'e/env')], { encoding: 'utf8' }).trim();
  const version = () => fs.readFileSync(path.join(work, 's/update.xml'), 'utf8').match(/version='([\d.]+)'\/>/)[1];
  const id = setup();
  assert.match(id, /^[a-p]{32}$/);
  assert(fs.readFileSync(path.join(work, 'e/env'), 'utf8').includes(`chrome-extension://${id}`));
  const before = version();
  setup();
  assert.strictEqual(version(), before);
  fs.appendFileSync(path.join(extension, 'common.js'), '\n');
  assert.strictEqual(setup(), id);
  assert.notStrictEqual(version(), before);
  fs.rmSync(work, { recursive: true });
});

console.log(`\nSummary: ${passed} passed, 0 failed.\n`);
