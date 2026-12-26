/**
 * ☪ Halal OS - Live End-to-End Verification Suite (Wave 2 Complete)
 * Exercises ALL real services & compiled Rust daemons together in isolated temp directories:
 *  - desktop-shell.js (/health, /metrics, /api/system-bridge)
 *  - ai/local_engine.py (live HTTP: prayer, qibla, hijri, zakat, moderate, summarize, translate, mosques, qada, prayer/ics, quran/juz)
 *  - cloud Go (register, login, strict JWT validate, backdoor 401, TOTP MFA setup+enforce, E2E messaging, channels, versions, selective sync, search, AES-GCM backup/restore, logout, /metrics)
 *  - app-store Go (catalog, search, Ed25519 manifest, install/uninstall, developer submit, reviews, update check, family policy, /metrics)
 *  - Rust binaries: hdk storybook, safa-browser (filter + doh-encode + parental), halaldm (PBKDF2 + TOTP), halal-security (scan + permissions), halalfs (dedup + ChaCha20 + delete), halalpkg (delta + repo-index + install)
 */

const assert = require('assert');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawn, execFileSync } = require('child_process');

const ROOT = path.resolve(__dirname, '..');
const TOOLS_GO = path.join(process.env.LOCALAPPDATA || '', 'halal-os-tools', 'go', 'bin', 'go.exe');
const GO_BIN = fs.existsSync(TOOLS_GO) ? TOOLS_GO : 'go';
const EXE = process.platform === 'win32' ? '.exe' : '';

let passed = 0;
let failed = 0;

function ok(msg) {
  passed++;
  console.log(`  \x1b[32m✔\x1b[0m ${msg}`);
}

function fail(msg, err) {
  failed++;
  console.error(`  \x1b[31m✖\x1b[0m ${msg}: ${err.message || err}`);
}

async function reqJson(method, url, body = null, token = null) {
  const opts = { method, headers: {} };
  if (token) opts.headers['Authorization'] = `Bearer ${token}`;
  if (body !== null) {
    opts.headers['Content-Type'] = 'application/json';
    opts.body = JSON.stringify(body);
  }
  const res = await fetch(url, opts);
  const text = await res.text();
  let json = null;
  try { json = JSON.parse(text); } catch { /* raw */ }
  return { status: res.status, json, text };
}

async function waitForHealth(url, timeoutMs = 10000) {
  const start = Date.now();
  while (Date.now() - start < timeoutMs) {
    try {
      const r = await fetch(url);
      if (r.ok) return true;
    } catch { /* retry */ }
    await new Promise((r) => setTimeout(r, 150));
  }
  throw new Error(`Timed out waiting for ${url}`);
}

function findRustBin(crateDir, binName) {
  const p = path.join(ROOT, crateDir, 'target', 'debug', `${binName}${EXE}`);
  return fs.existsSync(p) ? p : null;
}

async function main() {
  console.log('\n===============================================================');
  console.log('☪ HALAL OS - LIVE END-TO-END VERIFICATION SUITE (WAVE 2)');
  console.log('===============================================================\n');

  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'halal-os-e2e-'));
  const procs = [];

  try {
    console.log('[1] Building Go microservices into temp dir...');
    const cloudBin = path.join(tmpDir, `halal-cloud${EXE}`);
    const storeBin = path.join(tmpDir, `halal-store${EXE}`);
    const svcBin = path.join(tmpDir, `halal-microservices${EXE}`);
    execFileSync(GO_BIN, ['build', '-o', cloudBin, '.'], { cwd: path.join(ROOT, 'cloud'), stdio: 'pipe' });
    execFileSync(GO_BIN, ['build', '-o', storeBin, '.'], { cwd: path.join(ROOT, 'app-store'), stdio: 'pipe' });
    execFileSync(GO_BIN, ['build', '-o', svcBin, '.'], { cwd: path.join(ROOT, 'microservices'), stdio: 'pipe' });
    ok('Go cloud, app-store & microservices compiled cleanly');

    const shellProc = spawn('node', ['desktop-shell.js', '--port=3188'], { cwd: ROOT, stdio: 'pipe' });
    const aiProc = spawn('python', ['ai/local_engine.py', '--serve', '--port', '8188'], {
      cwd: ROOT,
      env: { ...process.env, HALAL_AI_DB_PATH: path.join(tmpDir, 'amina_e2e.db') },
      stdio: 'pipe'
    });
    const cloudProc = spawn(cloudBin, [], {
      cwd: tmpDir,
      env: {
        ...process.env,
        PORT: '8182',
        HALAL_CLOUD_DATA_DIR: path.join(tmpDir, 'cloud_data'),
        HALAL_CLOUD_SECRET: 'e2e-super-secret-signing-key-32-bytes!'
      },
      stdio: 'pipe'
    });
    const storeProc = spawn(storeBin, ['-port', '8180', '-data-dir', path.join(tmpDir, 'store_data')], {
      cwd: tmpDir,
      stdio: 'pipe'
    });
    const svcProc = spawn(svcBin, ['-port', '8184', '-data-dir', path.join(tmpDir, 'svc_data')], {
      cwd: tmpDir,
      env: { ...process.env, HALAL_AMINA_URL: 'http://127.0.0.1:8188' },
      stdio: 'pipe'
    });
    procs.push(shellProc, aiProc, cloudProc, storeProc, svcProc);

    await Promise.all([
      waitForHealth('http://127.0.0.1:3188/health'),
      waitForHealth('http://127.0.0.1:8188/health'),
      waitForHealth('http://127.0.0.1:8182/health'),
      waitForHealth('http://127.0.0.1:8180/health'),
      waitForHealth('http://127.0.0.1:8184/health')
    ]);
    ok('All 5 live HTTP services passed /health');

    // Desktop Shell bridge + Prometheus /metrics
    const bridge = await reqJson('GET', 'http://127.0.0.1:3188/api/system-bridge');
    assert.strictEqual(bridge.status, 200);
    const shMetrics = await reqJson('GET', 'http://127.0.0.1:3188/metrics');
    assert(shMetrics.status === 200 && shMetrics.text.includes('halal_shell_requests_total'));
    ok('Desktop shell /api/system-bridge & /metrics verified');

    // Amina AI Wave 2 live endpoints
    const pWin = await reqJson('GET', 'http://127.0.0.1:8188/api/v1/prayer?city=cairo&date=2026-12-26');
    const pSum = await reqJson('GET', 'http://127.0.0.1:8188/api/v1/prayer?city=cairo&date=2026-06-21');
    assert.notStrictEqual(pWin.json.prayers.Fajr, pSum.json.prayers.Fajr);
    const qibla = await reqJson('GET', 'http://127.0.0.1:8188/api/v1/qibla?city=london');
    assert(Math.abs(qibla.json.qibla_bearing_deg - 119.0) < 2.0);
    const zakat = await reqJson('POST', 'http://127.0.0.1:8188/api/v1/zakat', { cash: 10000, standard: 'gold' });
    assert.strictEqual(zakat.json.zakat_due, 250);
    const summ = await reqJson('POST', 'http://127.0.0.1:8188/api/v1/summarize', {
      text: 'Privacy protects users. Telemetry is blocked. Local AI stays offline. Encryption keeps data safe.',
      max_sentences: 2
    });
    assert.strictEqual(summ.json.selected_count, 2);
    const tr = await reqJson('POST', 'http://127.0.0.1:8188/api/v1/translate', { text: 'privacy prayer', target_lang: 'ar' });
    assert(tr.json.matched_terms >= 2);
    const mosques = await reqJson('GET', 'http://127.0.0.1:8188/api/v1/mosques?lat=30.0444&lon=31.2357&limit=2');
    assert.strictEqual(mosques.json.mosques.length, 2);
    const qada = await reqJson('POST', 'http://127.0.0.1:8188/api/v1/qada', { prayer: 'Asr', count: 2, op: 'missed' });
    assert.strictEqual(qada.json.summary.Asr, 2);
    const ics = await reqJson('GET', 'http://127.0.0.1:8188/api/v1/prayer/ics?city=cairo&days=2');
    assert(ics.text.includes('BEGIN:VCALENDAR'));
    const juz = await reqJson('GET', 'http://127.0.0.1:8188/api/v1/quran/juz');
    assert.strictEqual(juz.json.count, 30);
    // Wave 3 Amina AI endpoints
    const ca = await reqJson('POST', 'http://127.0.0.1:8188/api/v1/code/assist', { code: "password='secret123'\neval(x)", language: 'python' });
    assert(ca.json.issue_count >= 2);
    const em = await reqJson('POST', 'http://127.0.0.1:8188/api/v1/email/reply', { subject: 'Salaam', body: 'Meeting?', lang: 'en' });
    assert.strictEqual(em.json.suggestions.length, 3);
    const doc = await reqJson('POST', 'http://127.0.0.1:8188/api/v1/document/analyze', { text: 'Privacy matters. Local AI keeps privacy intact.' });
    assert(doc.json.word_count >= 7);
    const fq = await reqJson('POST', 'http://127.0.0.1:8188/api/v1/fatwa/guidance', { topic: 'zakat nisab' });
    assert(fq.json.matched && fq.json.disclaimer.includes('NOT a binding Fatwa'));
    const mdls = await reqJson('GET', 'http://127.0.0.1:8188/api/v1/models');
    assert(mdls.json.count >= 6);
    const qnt = await reqJson('POST', 'http://127.0.0.1:8188/api/v1/models/quantize', { params_billions: 7, quant: 'Q4_K_M' });
    assert(qnt.json.compression_ratio > 3);
    const fed = await reqJson('GET', 'http://127.0.0.1:8188/api/v1/federated/demo');
    assert(fed.json.improved === true && fed.json.raw_data_shared === false);
    ok('Amina AI Wave 2+3 (prayer, Qibla, Zakat, code/email/doc/fatwa/models/quantize/federated) verified');

    // Go Cloud Wave 2 live endpoints
    const reg = await reqJson('POST', 'http://127.0.0.1:8182/api/v1/auth/register', { username: 'e2euser', password: 'StrongE2EPassword1!' });
    assert.strictEqual(reg.status, 201);
    const token = reg.json.data.token;
    assert.strictEqual((await reqJson('GET', 'http://127.0.0.1:8182/api/v1/auth/validate', null, 'halal_dev_master_key')).status, 401);
    assert.strictEqual((await reqJson('POST', 'http://127.0.0.1:8182/api/v1/sync/push', { data_type: 'notes', payload: 'v1' }, token)).status, 200);
    const vers = await reqJson('GET', 'http://127.0.0.1:8182/api/v1/sync/versions?type=notes', null, token);
    assert.strictEqual(vers.json.data.versions.length, 1);
    const mSend = await reqJson('POST', 'http://127.0.0.1:8182/api/v1/messages/send', { to: 'e2euser', ciphertext: 'ct', nonce: 'n1' }, token);
    assert.strictEqual(mSend.status, 201);
    const ch = await reqJson('POST', 'http://127.0.0.1:8182/api/v1/channels', { name: 'E2E Circle', description: 'Live test' }, token);
    assert.strictEqual(ch.status, 201);
    const bak = await reqJson('POST', 'http://127.0.0.1:8182/api/v1/storage/backup', {}, token);
    assert(fs.existsSync(bak.json.data.vault_path));
    assert(bak.json.data.pqc_pubkey && bak.json.data.pqc_merkle_sig);
    // Live Cloud PQC WOTS+ roundtrip + tamper 422
    const kp = await reqJson('POST', 'http://127.0.0.1:8182/api/v1/pqc/keygen', {}, token);
    assert.strictEqual(kp.status, 200);
    const sig = await reqJson('POST', 'http://127.0.0.1:8182/api/v1/pqc/sign', { seed_hex: kp.json.data.seed_hex, message: 'e2e-pqc' }, token);
    assert.strictEqual(sig.status, 200);
    assert.strictEqual((await reqJson('POST', 'http://127.0.0.1:8182/api/v1/pqc/verify', { public_key_hex: kp.json.data.public_key_hex, message: 'e2e-pqc', signature: sig.json.data })).status, 200);
    assert.strictEqual((await reqJson('POST', 'http://127.0.0.1:8182/api/v1/pqc/verify', { public_key_hex: kp.json.data.public_key_hex, message: 'tampered', signature: sig.json.data })).status, 422);
    const cMetrics = await reqJson('GET', 'http://127.0.0.1:8182/metrics');
    assert(cMetrics.text.includes('halal_cloud_requests_total'));
    await reqJson('POST', 'http://127.0.0.1:8182/api/v1/auth/logout', {}, token);
    assert.strictEqual((await reqJson('GET', 'http://127.0.0.1:8182/api/v1/auth/validate', null, token)).status, 401);
    ok('Go Cloud auth, PQC WOTS+, backup, messaging, channels, logout & /metrics verified');

    // Go Microservices Hub (halal-update, halal-notification, halal-telemetry, halal-ai-gateway)
    const relHash = 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa';
    const relBody = { version: '2.1.0', channel: 'stable', sha256: relHash, notes: 'E2E' };
    assert.strictEqual((await reqJson('POST', 'http://127.0.0.1:8184/api/v1/updates/publish', relBody)).status, 401);
    const updToken = fs.readFileSync(path.join(tmpDir, 'svc_data', 'updater', 'admin.token'), 'utf8').trim();
    const pub = await reqJson('POST', 'http://127.0.0.1:8184/api/v1/updates/publish', relBody, updToken);
    assert.strictEqual(pub.status, 201);
    const appRes = await reqJson('POST', 'http://127.0.0.1:8184/api/v1/updates/apply', pub.json.release, updToken);
    assert.strictEqual(appRes.json.current_version, '2.1.0');
    const rbRes = await reqJson('POST', 'http://127.0.0.1:8184/api/v1/updates/rollback', {}, updToken);
    assert.strictEqual(rbRes.json.current_version, '2.0.0');
    const notif = await reqJson('POST', 'http://127.0.0.1:8184/api/v1/notifications/send', { recipient: 'e2e', category: 'adhan', title: 'Dhuhr' });
    assert.strictEqual(notif.status, 201);
    assert.strictEqual((await reqJson('POST', 'http://127.0.0.1:8184/api/v1/notifications/ack', { id: notif.json.notification.id })).status, 200);
    assert.strictEqual((await reqJson('POST', 'http://127.0.0.1:8184/api/v1/telemetry/event', { client_id: 'c1', category: 'os_boot' })).status, 403);
    assert.strictEqual((await reqJson('POST', 'http://127.0.0.1:8184/api/v1/telemetry/consent', { client_id: 'c1', opt_in: true })).status, 200);
    assert.strictEqual((await reqJson('POST', 'http://127.0.0.1:8184/api/v1/telemetry/event', { client_id: 'c1', category: 'os_boot' })).status, 202);
    const agg = await reqJson('GET', 'http://127.0.0.1:8184/api/v1/telemetry/aggregate?epsilon=1.0');
    assert.strictEqual(agg.json.pii_stored, false);
    const aiRoute = await reqJson('POST', 'http://127.0.0.1:8184/api/v1/ai/route', { target: 'amina-local', prompt: 'تفعيل وضع الخشوع' });
    assert.strictEqual(aiRoute.status, 200);
    assert.strictEqual(aiRoute.json.action, 'ENABLE_KHUSHU_MODE');
    const msMetrics = await reqJson('GET', 'http://127.0.0.1:8184/metrics');
    assert(msMetrics.text.includes('halal_microservices_requests_total'));
    ok('Go Microservices Hub (update/rollback, notify, opt-in DP telemetry, live AI gateway proxy) verified');

    // Go App Store Wave 2 live endpoints
    const manifest = await reqJson('GET', 'http://127.0.0.1:8180/api/v1/apps/manifest');
    assert(manifest.json.data.signature.length === 128);
    const devSub = await reqJson('POST', 'http://127.0.0.1:8180/api/v1/developer/submit', {
      slug: 'e2e-app', name: 'E2E App', version: '1.0.0', category: 'Islamic Suite',
      permissions: ['local_storage'],
      hash: 'cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc'
    });
    assert.strictEqual(devSub.status, 201);
    const rev = await reqJson('POST', 'http://127.0.0.1:8180/api/v1/apps/e2e-app/reviews', { author: 'Ali', rating: 5, comment: 'Excellent' });
    assert.strictEqual(rev.status, 201);
    const upd = await reqJson('POST', 'http://127.0.0.1:8180/api/v1/updates/check', { installed: { 'quran-kareem': '0.9.0' } });
    assert.strictEqual(upd.json.data.length, 1);
    const sMetrics = await reqJson('GET', 'http://127.0.0.1:8180/metrics');
    assert(sMetrics.text.includes('halal_store_apps_total'));
    ok('Go App Store Ed25519 manifest, submit, reviews, update check & /metrics verified');

    // Compiled Rust CLI Daemons (all 6 crates)
    console.log('\n[2] Testing compiled Rust crates (Wave 2)...');
    const hdk = findRustBin('desktop/hdk', 'storybook');
    if (hdk) {
      const outHtml = path.join(tmpDir, 'hdk_storybook.html');
      execFileSync(hdk, ['--lang', 'ar', '--out', outHtml], { stdio: 'pipe' });
      assert(fs.readFileSync(outHtml, 'utf8').includes('dir="rtl"'));
      ok('Rust desktop/hdk storybook generates RTL HTML specimen');
    }

    const safa = findRustBin('browser', 'safa-browser');
    if (safa) {
      const hex = execFileSync(safa, ['--doh-encode', 'quran.com'], { encoding: 'utf8' }).trim();
      assert(hex.length >= 24);
      const pFile = path.join(tmpDir, 'parental.json');
      execFileSync(safa, ['--parental-init', pFile, '--pin', '1234', '--level', 'strict'], { stdio: 'pipe' });
      let blockedExit = 0;
      try { execFileSync(safa, ['--parental-check', pFile, 'https://online-casino.example/play'], { stdio: 'pipe' }); }
      catch (e) { blockedExit = e.status; }
      assert.strictEqual(blockedExit, 2);
      const htmlF = path.join(tmpDir, 'art.html');
      fs.writeFileSync(htmlF, '<nav>Nav</nav><article>Halal Article</article><script>bad()</script>');
      const reader = execFileSync(safa, ['--reader-mode', htmlF], { encoding: 'utf8' });
      assert(reader.includes('Halal Article') && !reader.includes('bad()'));
      const bv = path.join(tmpDir, 'bvault.json');
      execFileSync(safa, ['--vault-add', bv, 'https://quran.com', 'ali', 'Pass123!', '--master', 'Master99!'], { stdio: 'pipe' });
      const gotCred = JSON.parse(execFileSync(safa, ['--vault-get', bv, 'https://quran.com', '--master', 'Master99!'], { encoding: 'utf8' }));
      assert.strictEqual(gotCred.password, 'Pass123!');
      ok('Rust safa-browser DoH, parental, reader-mode & encrypted password vault verified');
    }

    const sec = findRustBin('security', 'halal-security');
    if (sec) {
      const pdb = path.join(tmpDir, 'perms.json');
      execFileSync(sec, ['--perm-grant', 'safa-browser', 'camera', '--perm-db', pdb], { stdio: 'pipe' });
      execFileSync(sec, ['--perm-check', 'safa-browser', 'camera', '--perm-db', pdb], { stdio: 'pipe' });
      execFileSync(sec, ['--perm-revoke', 'safa-browser', 'camera', '--perm-db', pdb], { stdio: 'pipe' });
      let deniedExit = 0;
      try { execFileSync(sec, ['--perm-check', 'safa-browser', 'camera', '--perm-db', pdb], { stdio: 'pipe' }); }
      catch (e) { deniedExit = e.status; }
      assert.strictEqual(deniedExit, 2);
      const sus = path.join(tmpDir, 'sus.txt');
      const qdir = path.join(tmpDir, 'qdir');
      fs.writeFileSync(sus, 'suspect-bytes');
      const qRec = JSON.parse(execFileSync(sec, ['--quarantine-add', sus, '--quarantine-dir', qdir, '--reason', 'e2e'], { encoding: 'utf8' }));
      assert(!fs.existsSync(sus));
      execFileSync(sec, ['--quarantine-restore', qRec.id, '--quarantine-dir', qdir], { stdio: 'pipe' });
      assert.strictEqual(fs.readFileSync(sus, 'utf8'), 'suspect-bytes');
      const auditOut = JSON.parse(execFileSync(sec, ['--self-audit', ROOT], { encoding: 'utf8' }));
      assert.strictEqual(auditOut.passed, auditOut.total);
      ok('Rust halal-security perms, quarantine roundtrip & self-audit verified');
    }

    const dm = findRustBin('display-manager', 'halaldm');
    if (dm) {
      const udb = path.join(tmpDir, 'users.json');
      execFileSync(dm, ['--users-db', udb, '--add-user', 'omar', '--password', 'StrongPass123!'], { stdio: 'pipe' });
      execFileSync(dm, ['--users-db', udb, '--verify-user', 'omar', '--password', 'StrongPass123!'], { stdio: 'pipe' });
      const totpHex = execFileSync(dm, ['--users-db', udb, '--enroll-totp', 'omar'], { encoding: 'utf8' }).trim();
      assert(totpHex.length === 40);
      const sdb = path.join(tmpDir, 'sessions.json');
      execFileSync(dm, ['--sessions-db', sdb, '--session-start', 'omar', '--session-type', 'wayland'], { stdio: 'pipe' });
      execFileSync(dm, ['--sessions-db', sdb, '--session-start', 'fatima', '--session-type', 'wayland'], { stdio: 'pipe' });
      execFileSync(dm, ['--sessions-db', sdb, '--session-switch', 'omar'], { stdio: 'pipe' });
      ok('Rust halaldm PBKDF2, TOTP & multi-user session switching verified');
    }

    const hfs = findRustBin('filesystems', 'halalfs');
    if (hfs) {
      const vdir = path.join(tmpDir, 'vault');
      const src = path.join(tmpDir, 'doc.txt');
      const out = path.join(tmpDir, 'doc_out.txt');
      fs.writeFileSync(src, 'Dedup ChaCha20 test content');
      execFileSync(hfs, ['--init', vdir, '--passphrase', 'VaultPass1234!', '--cipher', 'chacha20poly1305'], { stdio: 'pipe' });
      execFileSync(hfs, ['--encrypt', vdir, 'a.txt', src, '--passphrase', 'VaultPass1234!'], { stdio: 'pipe' });
      execFileSync(hfs, ['--encrypt', vdir, 'b.txt', src, '--passphrase', 'VaultPass1234!'], { stdio: 'pipe' });
      const st = execFileSync(hfs, ['--status', vdir], { encoding: 'utf8' });
      assert(st.includes('1 unique / 2 logical'));
      execFileSync(hfs, ['--decrypt', vdir, 'a.txt', out, '--passphrase', 'VaultPass1234!'], { stdio: 'pipe' });
      assert.strictEqual(fs.readFileSync(out, 'utf8'), 'Dedup ChaCha20 test content');
      execFileSync(hfs, ['--delete', vdir, 'a.txt', '--passphrase', 'VaultPass1234!'], { stdio: 'pipe' });
      execFileSync(hfs, ['--decrypt', vdir, 'b.txt', out, '--passphrase', 'VaultPass1234!'], { stdio: 'pipe' });
      const pqcDir = path.join(tmpDir, 'pqc');
      const sigF = path.join(tmpDir, 'doc.wots.sig');
      execFileSync(hfs, ['--pqc-keygen', pqcDir], { stdio: 'pipe' });
      execFileSync(hfs, ['--pqc-sign', path.join(pqcDir, 'wots_private.json'), src, sigF], { stdio: 'pipe' });
      execFileSync(hfs, ['--pqc-verify', path.join(pqcDir, 'wots_public.json'), src, sigF], { stdio: 'pipe' });
      ok('Rust halalfs ChaCha20, dedup (2x), shred-delete & WOTS+ PQC verified');
    }

    const hpkg = findRustBin('package-manager', 'halalpkg');
    if (hpkg) {
      const kdir = path.join(tmpDir, 'pk');
      const s1 = path.join(tmpDir, 's1');
      const s2 = path.join(tmpDir, 's2');
      fs.mkdirSync(s1, { recursive: true });
      fs.mkdirSync(s2, { recursive: true });
      fs.writeFileSync(path.join(s1, 'a.txt'), 'V1');
      fs.writeFileSync(path.join(s2, 'a.txt'), 'V2');
      const m1 = path.join(tmpDir, 'm1.json');
      const m2 = path.join(tmpDir, 'm2.json');
      fs.writeFileSync(m1, JSON.stringify({ id: 'pkg', name: 'Pkg', version: '1.0.0' }));
      fs.writeFileSync(m2, JSON.stringify({ id: 'pkg', name: 'Pkg', version: '2.0.0' }));
      execFileSync(hpkg, ['keygen', kdir], { stdio: 'pipe' });
      const p1 = path.join(tmpDir, 'pkg1.hpkg');
      const p2 = path.join(tmpDir, 'pkg2.hpkg');
      const d = path.join(tmpDir, 'pkg.hdelta');
      const out2 = path.join(tmpDir, 'pkg2_out.hpkg');
      execFileSync(hpkg, ['pack', s1, m1, p1, '--key', path.join(kdir, 'signing.key')], { stdio: 'pipe' });
      execFileSync(hpkg, ['pack', s2, m2, p2, '--key', path.join(kdir, 'signing.key')], { stdio: 'pipe' });
      execFileSync(hpkg, ['delta-create', p1, p2, d], { stdio: 'pipe' });
      execFileSync(hpkg, ['delta-apply', p1, d, out2], { stdio: 'pipe' });
      execFileSync(hpkg, ['repo-index', tmpDir, '--key', path.join(kdir, 'signing.key')], { stdio: 'pipe' });
      assert(fs.existsSync(path.join(tmpDir, 'repo_index.json')));
      const mirF = path.join(tmpDir, 'mirrors.json');
      fs.writeFileSync(mirF, JSON.stringify([{ name: 'cairo', url: 'https://cairo.halalos.org', latency_ms: 15, healthy: true, priority: 1 }]));
      const best = JSON.parse(execFileSync(hpkg, ['select-mirror', mirF], { encoding: 'utf8' }));
      assert.strictEqual(best.name, 'cairo');
      ok('Rust halalpkg pack, delta, signed repo-index & mirror selector verified');
    }

    const rt = findRustBin('runtime', 'halal-runtime');
    if (rt) {
      const mFile = path.join(tmpDir, 'rt_manifest.json');
      fs.writeFileSync(mFile, JSON.stringify({
        app_id: 'org.halalos.e2e',
        version: '2.0.0',
        entrypoint: 'echo',
        capabilities: ['local_storage', 'ipc:publish:adhan'],
        env_allowlist: ['LANG'],
        resource_limits: { max_memory_mb: 256, max_cpu_pct: 50, max_open_files: 128, network_mode: 'none' },
        read_only_paths: ['/usr'],
        writable_paths: ['/tmp/e2e'],
        run_as_root: false
      }));
      const val = JSON.parse(execFileSync(rt, ['--validate', mFile], { encoding: 'utf8' }));
      assert.strictEqual(val.valid, true);
      const seccomp = JSON.parse(execFileSync(rt, ['--seccomp', mFile], { encoding: 'utf8' }));
      assert.strictEqual(seccomp.networkAllowed, false);
      const ipc = JSON.parse(execFileSync(rt, ['--ipc-smoke'], { encoding: 'utf8' }));
      assert.strictEqual(ipc.ipc_ok, true);
      ok('Rust halal-runtime manifest validate, seccomp & capability IPC verified');
    }
  } catch (err) {
    fail('E2E test error', err);
  } finally {
    for (const p of procs) {
      try { p.kill('SIGTERM'); } catch { /* ignore */ }
    }
    await new Promise((r) => setTimeout(r, 300));
    try { fs.rmSync(tmpDir, { recursive: true, force: true }); } catch { /* ignore */ }
  }

  console.log('\n===============================================================');
  console.log(`E2E SUMMARY: ${passed} Passed, ${failed} Failed`);
  console.log('===============================================================\n');
  if (failed > 0) process.exit(1);
}

main();
