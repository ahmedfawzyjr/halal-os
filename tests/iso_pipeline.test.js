/**
 * ☪ Halal OS - Automated ISO Pipeline & Virtualization Test Suite
 * Validates ISO generation scripts, Docker multi-stage build definitions,
 * Calamares installer configurations, systemd services, and QEMU virtualization harnesses.
 */

const fs = require('fs');
const path = require('path');
const { spawnSync } = require('child_process');

const ROOT_DIR = path.resolve(__dirname, '..');
const INFRA_DIR = path.join(ROOT_DIR, 'infrastructure');
const SERVICES_DIR = path.join(INFRA_DIR, 'services');
const INSTALLER_DIR = path.join(INFRA_DIR, 'installer');
const BRANDING_DIR = path.join(INSTALLER_DIR, 'branding');
const WORKFLOWS_DIR = path.join(ROOT_DIR, '.github', 'workflows');

let testsPassed = 0;
let testsFailed = 0;

function assert(condition, message) {
    if (condition) {
        console.log(`  \x1b[32m✔\x1b[0m ${message}`);
        testsPassed++;
    } else {
        console.error(`  \x1b[31m✖\x1b[0m ${message}`);
        testsFailed++;
    }
}

function suite(title, fn) {
    console.log(`\n\x1b[1m\x1b[36m▶ ${title}\x1b[0m`);
    fn();
}

console.log('=================================================================');
console.log('☪  Halal OS ISO Compilation & Virtualization Test Suite  ☪');
console.log('=================================================================');

// 1. ISO Build Script Verification
suite('1. ISO Build Script (infrastructure/build_iso.sh)', () => {
    const scriptPath = path.join(INFRA_DIR, 'build_iso.sh');
    assert(fs.existsSync(scriptPath), 'build_iso.sh exists');

    const content = fs.readFileSync(scriptPath, 'utf8');
    assert(content.startsWith('#!/bin/bash'), 'Has valid bash shebang');
    assert(content.includes('set -e'), 'Enforces exit on error (set -e)');
    assert(content.includes('DEBIAN_RELEASE="bookworm"'), 'Targets Debian 12 Bookworm release');
    assert(content.includes('debootstrap'), 'Includes debootstrap stage');
    assert(content.includes('mksquashfs'), 'Generates compressed SquashFS live filesystem');
    assert(content.includes('./make_iso.sh'), 'Produces the hybrid ISO with the signed boot files');
    assert(content.includes('security=apparmor') && !content.includes('security=halal'), 'Keeps AppArmor on (security=halal names no LSM and would disable it)');
    assert(content.includes('Bismillah - Sovereign Mode'), 'Features Islamic sovereign GRUB boot menu entry');
    assert(content.includes('toram'), 'Supports transient 100% RAM live-boot mode');
    assert(content.includes('umount'), 'Cleans up chroot mounts (/dev, /proc, /sys)');
});

// 2. Docker Containerized Builder
suite('2. Containerized ISO Builder (Dockerfile.builder & Runner Scripts)', () => {
    const dockerfilePath = path.join(INFRA_DIR, 'Dockerfile.builder');
    assert(fs.existsSync(dockerfilePath), 'Dockerfile.builder exists');

    const dockerContent = fs.readFileSync(dockerfilePath, 'utf8');
    assert(dockerContent.includes('FROM debian:bookworm-slim'), 'Uses official Debian Bookworm base');
    assert(dockerContent.includes('debootstrap') && dockerContent.includes('xorriso'), 'Installs core ISO authoring packages');
    assert(dockerContent.includes('rustup') || dockerContent.includes('cargo'), 'Installs Rust build toolchain');
    assert(dockerContent.includes('go1.27.5') || dockerContent.includes('golang'), 'Installs Go toolchain');
    assert(dockerContent.includes('build_iso.sh'), 'Configures build_iso.sh as container entrypoint');

    const bashRunner = path.join(INFRA_DIR, 'build_iso_docker.sh');
    assert(fs.existsSync(bashRunner), 'build_iso_docker.sh exists');
    const bashRunnerContent = fs.readFileSync(bashRunner, 'utf8');
    assert(bashRunnerContent.includes('--privileged'), 'Runs container in privileged mode for chroot/loopback mounts');

    const ps1Runner = path.join(INFRA_DIR, 'build_iso_docker.ps1');
    assert(fs.existsSync(ps1Runner), 'build_iso_docker.ps1 exists');
    const ps1RunnerContent = fs.readFileSync(ps1Runner, 'utf8');
    assert(ps1RunnerContent.includes('--privileged'), 'Windows script specifies --privileged container execution');
});

// 3. Calamares Installer & Islamic Emerald Branding
suite('3. Calamares Installer & Islamic Branding', () => {
    const configPath = path.join(INSTALLER_DIR, 'calamares-config.yaml');
    assert(fs.existsSync(configPath), 'calamares-config.yaml exists');

    const configContent = fs.readFileSync(configPath, 'utf8');
    assert(configContent.includes('branding: halalos'), 'Points to halalos branding descriptor');
    assert(configContent.includes('unpackfs') && configContent.includes('bootloader'), 'Defines complete installation sequence');

    const welcomePath = path.join(INSTALLER_DIR, 'modules', 'welcome.conf');
    assert(fs.existsSync(welcomePath), 'welcome.conf exists');
    const welcomeContent = fs.readFileSync(welcomePath, 'utf8');
    assert(welcomeContent.includes('internetCheckUrl:   ""'), 'Allows 100% sovereign offline installation');

    const brandingPath = path.join(BRANDING_DIR, 'branding.desc');
    assert(fs.existsSync(brandingPath), 'branding.desc exists');
    const brandingContent = fs.readFileSync(brandingPath, 'utf8');
    assert(brandingContent.includes('Halal OS 2.0 (Sovereign Edition)'), 'Specifies official versioned name');
    assert(brandingContent.includes('#0d4d3a'), 'Features Halal OS emerald theme color (#0d4d3a)');

    const qssPath = path.join(BRANDING_DIR, 'stylesheet.qss');
    assert(fs.existsSync(qssPath), 'stylesheet.qss exists');
    const qssContent = fs.readFileSync(qssPath, 'utf8');
    assert(qssContent.includes('#0d4d3a') && qssContent.includes('#d4af37'), 'Includes emerald & gold QSS palettes');
});

// 4. Cross-Platform QEMU Virtualization Runner
suite('4. QEMU Virtualization Sandbox (run_qemu.sh & run_qemu.ps1)', () => {
    const bashRunner = path.join(INFRA_DIR, 'run_qemu.sh');
    assert(fs.existsSync(bashRunner), 'run_qemu.sh exists');

    const bashContent = fs.readFileSync(bashRunner, 'utf8');
    assert(bashContent.includes('kvm') && bashContent.includes('hvf'), 'Supports Linux KVM & macOS HVF hardware acceleration');
    assert(bashContent.includes('hostfwd=tcp::3000-:3000'), 'Maps desktop shell port 3000 to host');
    assert(bashContent.includes('hostfwd=tcp::8088-:8088'), 'Maps Amina AI engine port 8088 to host');
    assert(bashContent.includes('virtio'), 'Configures VirtIO fast disk & network controllers');

    const ps1Runner = path.join(INFRA_DIR, 'run_qemu.ps1');
    assert(fs.existsSync(ps1Runner), 'run_qemu.ps1 exists');

    const ps1Content = fs.readFileSync(ps1Runner, 'utf8');
    assert(ps1Content.includes('whpx'), 'Supports Windows Hypervisor Platform (WHPX) acceleration');
    assert(ps1Content.includes('qemu-system-x86_64.exe'), 'Checks Windows system paths for QEMU executable');
    assert(ps1Content.includes('intel-hda') || ps1Content.includes('audiodev'), 'Configures audio hardware device');
});

// 5. Systemd Sovereign Service Units
suite('5. Sovereign Systemd Unit Files (infrastructure/services/)', () => {
    const expectedServices = [
        { file: 'halal-ai.service', port: '8088', desc: 'Amina Local AI' },
        { file: 'halal-cloud.service', port: '8082', desc: 'Sovereign Cloud' },
        { file: 'halal-store.service', port: '8080', desc: 'Islamic App Store' },
        { file: 'halal-firewall.service', port: null, desc: 'Amanah Shield' },
        { file: 'halal-display.service', port: null, desc: 'Wayland Greeter' }
    ];

    for (const svc of expectedServices) {
        const svcPath = path.join(SERVICES_DIR, svc.file);
        assert(fs.existsSync(svcPath), `${svc.file} exists (${svc.desc})`);
        const content = fs.readFileSync(svcPath, 'utf8');
        assert(content.includes('[Unit]') && content.includes('[Service]') && content.includes('[Install]'), `${svc.file} has standard systemd sections`);
        assert(content.includes('Restart=') || content.includes('RemainAfterExit='), `${svc.file} defines lifecycle/restart policy`);
    }
});

// 6. CI/CD Pipeline Automation
suite('6. GitHub Actions CI/CD (build-iso.yml)', () => {
    const workflowPath = path.join(WORKFLOWS_DIR, 'build-iso.yml');
    assert(fs.existsSync(workflowPath), 'build-iso.yml exists');

    const workflowContent = fs.readFileSync(workflowPath, 'utf8');
    assert(workflowContent.includes('docker build'), 'Includes Docker build step');
    assert(workflowContent.includes('sha256sum'), 'Calculates SHA256 integrity checksums');
    assert(workflowContent.includes('upload-artifact'), 'Uploads ISO artifact');
    assert(workflowContent.includes('softprops/action-gh-release'), 'Publishes release on Git tag push');

    const workflow = fs.readFileSync(workflowPath, 'utf8');
    const buildScript = fs.readFileSync(path.join(INFRA_DIR, 'build_iso.sh'), 'utf8');
    const kernelLines = buildScript.match(/^ +linux \/boot\/vmlinuz.*$/gm);
    assert(/infrastructure\/qemu_boot_test\.sh dist\/halal-os-v2\.0-amd64\.iso/.test(workflow), 'Boot test runs qemu_boot_test.sh on the built ISO');
    assert(!/qemu[^\n]*\|\| true/.test(workflow) && !workflow.includes('test -s /tmp/qemu-boot.log'), 'Boot test result is not ignored');
    assert(kernelLines.length === 3 && kernelLines.every((l) => l.includes('console=ttyS0,115200 console=tty0')), 'Every GRUB entry has a serial console, with the screen as primary');
});

// 8. Desktop session, browser and disk installer inside the ISO
suite('8. Live desktop, browser & disk installer', () => {
    const read = (...p) => fs.readFileSync(path.join(...p), 'utf8');
    const script = read(INFRA_DIR, 'build_iso.sh');
    const packages = read(INFRA_DIR, 'iso_packages.txt').split('\n').map((l) => l.trim()).filter((l) => l && !l.startsWith('#'));
    const rootfs = path.join(INFRA_DIR, 'iso_root');

    for (const pkg of ['lightdm', 'plasma-desktop', 'kwin-x11', 'nodejs', 'chromium', 'calamares', 'fdisk', 'grub2-common', 'grub-pc-bin', 'grub-efi-amd64-bin']) {
        assert(packages.includes(pkg), `ISO installs ${pkg}`);
    }
    assert(new Set(packages).size === packages.length, 'Package list has no duplicates');
    const chroots = script.match(/chroot "\$WORKDIR\/chroot" \/bin\/bash.*$/gm);
    assert(chroots.length >= 2 && chroots.every((l) => l.includes('/bin/bash -e')), 'A failed command inside the chroot fails the build');
    assert(script.includes('iso_packages.txt') && script.includes('iso_root/.'), 'Build uses the package list and root overlay');
    assert(!/mksquashfs.*-e boot/.test(script), 'Kernel and initrd stay in the image, so the installed system can boot');
    assert(!/systemctl enable halal-display/.test(script) && !read(SERVICES_DIR, 'halal-display.service').includes('Alias=display-manager.service'), 'halal-display does not replace LightDM');
    for (const svc of fs.readdirSync(SERVICES_DIR).filter((f) => !['halal-display.service', 'halal-management.service'].includes(f) && read(SERVICES_DIR, f).includes('[Install]'))) {
        assert(new RegExp(`systemctl enable[^\\n]*${svc}`).test(script.replace(/\\\n/g, ' ')), `${svc} is enabled in the ISO`);
    }

    // No account with a known password may reach the installed system
    assert(/useradd --system [^\n]*halal$/m.test(script) && !/halal:\$?\{?[^"\n]*" \| chpasswd/.test(script), 'The halal service account has no password');
    const cleanup = read(INSTALLER_DIR, 'modules', 'shellprocess.conf');
    const liveOnly = ['etc/lightdm/lightdm.conf.d/90-halal-live.conf', 'etc/sudoers.d/halal-live', 'usr/share/applications/halal-installer.desktop', 'usr/local/bin/halal-install', 'usr/local/lib/halal-install'];
    for (const f of liveOnly) {
        assert(fs.existsSync(path.join(rootfs, f)) && cleanup.includes(`/${f}`), `Installer removes live-only /${f}`);
    }
    assert(/defaultGroups:[^]*- name: sudo\n/.test(read(INSTALLER_DIR, 'modules', 'users.conf')), 'The new user may administer the computer');
    assert(cleanup.includes("/^greeter-session *=/d' /etc/lightdm/lightdm.conf"), 'The installed system keeps our login screen');
    assert(/^username: +live$/m.test(read(INSTALLER_DIR, 'modules', 'removeuser.conf')), 'Installer removes the live user');

    const settings = read(INSTALLER_DIR, 'calamares-config.yaml');
    const exec = settings.split('- exec:')[1].split('- show:')[0].match(/- [a-z@-]+/g).map((s) => s.slice(2));
    const before = (a, b) => exec.includes(a) && exec.includes(b) && exec.indexOf(a) < exec.indexOf(b);
    assert(before('unpackfs', 'removeuser') && before('removeuser', 'users'), 'Live user is removed before the real user is created');
    assert(before('shellprocess', 'initramfs') && before('initramfs', 'bootloader'), 'Live packages go before the initramfs is built');
    assert(read(INSTALLER_DIR, 'modules', 'unpackfs.conf').includes('/run/live/medium/live/filesystem.squashfs'), 'Installer copies the live image');

    // Calamares asks for a partition up to the last sector; GPT needs that space
    if (spawnSync('sfdisk', ['--version']).status === 0) {
        const disk = path.join(fs.mkdtempSync(path.join(require('os').tmpdir(), 'halal-disk-')), 'disk.img');
        fs.writeFileSync(disk, '');
        fs.truncateSync(disk, 1 << 30);
        const real = spawnSync('sh', ['-c', 'command -v sfdisk'], { encoding: 'utf8' }).stdout.trim();
        const sfdisk = (args, input) => spawnSync(path.join(rootfs, 'usr/local/lib/halal-install/sfdisk'), [...args, disk], { input, encoding: 'utf8', env: { ...process.env, HALAL_SFDISK: real } });
        sfdisk(['--wipe=always'], 'label: gpt\nwrite\n');
        assert(sfdisk(['--force', '--append'], 'start=4096 size=614400\nwrite\n').stdout.includes('Created a new partition 1'), 'A partition inside the disk is made as asked');
        assert(sfdisk(['--force', '--append'], `start=618496 size=${(1 << 21) - 618496}\nwrite\n`).stdout.includes('Created a new partition 2'), 'A partition up to the end of the disk leaves room for GPT');
        const table = sfdisk(['-d']).stdout;
        assert(/disk.img1 : start= +4096, size= +614400,/.test(table) && table.includes(`size=${String((1 << 21) - 33 - 618496).padStart(12)}`), 'Only the last partition was shortened');
        fs.rmSync(path.dirname(disk), { recursive: true });
    }

    const branding = read(BRANDING_DIR, 'branding.desc');
    for (const key of ['sidebarBackground', 'sidebarText', 'sidebarTextSelect', 'sidebarTextHighlight']) {
        assert(new RegExp(`^ +${key}:`, 'm').test(branding), `Branding sets ${key}`);
    }
    const files = [...branding.matchAll(/^ *(?:product(?:Logo|Icon|Welcome)|slideshow): +"([^"]+)"/gm)].map((m) => m[1]);
    assert(files.length === 4 && files.every((f) => fs.existsSync(path.join(BRANDING_DIR, f))), 'Every branding file exists');

    const policy = JSON.parse(read(ROOT_DIR, 'browser/chromium-policy/halal_managed_policies.json'));
    assert(!policy.ProxySettings.ProxyBypassList.includes('<-loopback>') && policy.ProxySettings.ProxyBypassList.includes('127.0.0.1'), 'Browser reaches the local shell without the proxy');

    const html = read(ROOT_DIR, 'index.html');
    const icons = read(ROOT_DIR, 'assets/icons/tabler/tabler-icons.css');
    const used = new Set((html + fs.readdirSync(ROOT_DIR).filter((f) => f.endsWith('.js')).map((f) => read(ROOT_DIR, f)).join('')).match(/(?<![\w-])ti-[a-z0-9]+(?:-[a-z0-9]+)*/g));
    const missing = [...used].filter((i) => !icons.includes(`.${i}:before`));
    assert(!/<link[^>]+href="https?:/.test(html) && missing.length === 0, `Icons work offline${missing.length ? `, missing: ${missing}` : ''}`);

    const workflow = read(WORKFLOWS_DIR, 'build-iso.yml');
    assert(/qemu_desktop_test\.py[^\n]*--firmware bios/.test(workflow) && /qemu_desktop_test\.py[^\n]*--firmware uefi/.test(workflow), 'CI installs the ISO to a disk with BIOS and UEFI');
});

// 7. Package.json Script Hooks
suite('7. NPM Lifecycle Scripts (package.json)', () => {
    const pkgPath = path.join(ROOT_DIR, 'package.json');
    assert(fs.existsSync(pkgPath), 'package.json exists');

    const pkg = JSON.parse(fs.readFileSync(pkgPath, 'utf8'));
    assert(pkg.scripts !== undefined, 'Has scripts dictionary');
    assert(pkg.scripts['build:iso'] !== undefined, 'Has "build:iso" script');
    assert(pkg.scripts['build:iso:docker'] !== undefined, 'Has "build:iso:docker" script');
    assert(pkg.scripts['qemu'] !== undefined, 'Has "qemu" virtualization runner script');
    assert(pkg.scripts['test:iso'] !== undefined, 'Has "test:iso" pipeline validation script');
});

console.log('=================================================================');
console.log(`Summary: ${testsPassed} Passed, ${testsFailed} Failed`);
console.log('=================================================================');

if (testsFailed > 0) {
    process.exit(1);
} else {
    process.exit(0);
}
