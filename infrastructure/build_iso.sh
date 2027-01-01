#!/bin/bash
# ☪ Halal OS - Sovereign Live ISO Build Automation Script
# Packages custom Rust daemons, Go microservices, Python local AI engine,
# and HDK Web Shell into a bootable sovereign Debian-based Live ISO.
#
# Prerequisite Packages: sudo apt install -y debootstrap xorriso squashfs-tools mtools grub-pc-bin grub-efi-amd64-bin binutils gcc make cargo golang python3 python3-pip

set -e

# Configuration
WORKDIR="/tmp/halal-os-build"
OUTDIR="./dist"
ISO_NAME="halal-os-v2.0-amd64.iso"
DEBIAN_RELEASE="bookworm"
MIRROR="http://deb.debian.org/debian/"

echo "================================================================="
echo "☪  Starting Halal OS Sovereign ISO Packaging Pipeline (v2.0)  ☪"
echo "================================================================="

# 1. Environment Verification
echo "[1/8] Verifying build dependencies..."
for cmd in debootstrap xorriso mksquashfs grub-mkimage mmd mkfs.vfat gcc make cargo go python3; do
    if ! command -v $cmd &> /dev/null; then
        echo "Error: Required build tool '$cmd' is not installed." >&2
        exit 1
    fi
done

# Prepare working directories
rm -rf "$WORKDIR"
mkdir -p "$WORKDIR/chroot"
mkdir -p "$WORKDIR/scratch"
mkdir -p "$WORKDIR/iso/boot/grub"
mkdir -p "$WORKDIR/iso/live"
mkdir -p "$OUTDIR"

# 2. Bootstrap Debian Base System
echo "[2/8] Bootstrapping Debian $DEBIAN_RELEASE base system..."
sudo debootstrap --arch=amd64 "$DEBIAN_RELEASE" "$WORKDIR/chroot" "$MIRROR"

# Configure local mount points for chroot
sudo mount --bind /dev "$WORKDIR/chroot/dev"
sudo mount --bind /proc "$WORKDIR/chroot/proc"
sudo mount --bind /sys "$WORKDIR/chroot/sys"

PACKAGES="$(grep -vE '^[[:space:]]*(#|$)' iso_packages.txt | tr '\n' ' ')"
sudo chroot "$WORKDIR/chroot" /bin/bash -e -s -- "${HALAL_LIVE_PASS:-live}" "$PACKAGES" <<'EOF'
export DEBIAN_FRONTEND=noninteractive
. /etc/os-release
MIRROR="$(awk '$1 == "deb" {print $2; exit}' /etc/apt/sources.list)"
cat > /etc/apt/sources.list <<SOURCES
deb $MIRROR $VERSION_CODENAME main contrib non-free-firmware
deb $MIRROR $VERSION_CODENAME-updates main contrib non-free-firmware
deb http://security.debian.org/debian-security $VERSION_CODENAME-security main contrib non-free-firmware
SOURCES
apt-get update
apt-get upgrade -y < /dev/null
apt-get install -y --no-install-recommends $2 < /dev/null

printf '%s\n' 'en_US.UTF-8 UTF-8' 'ar_EG.UTF-8 UTF-8' > /etc/locale.gen
locale-gen
echo 'LANG=en_US.UTF-8' > /etc/default/locale

# The services run as "halal", which nobody can log in to
useradd --system --user-group --home-dir /var/lib/halal-os --shell /usr/sbin/nologin halal

# The live session's user; the installer deletes it from the installed system
useradd -m -s /bin/bash -G sudo,audio,video,plugdev,netdev live
echo "live:$1" | chpasswd
EOF

# 3. Compile the Halal kernel module against the kernel that ships in the ISO
echo "[3/8] Building the halal kernel module (lsm_halal.c)..."
sudo cp -r ../kernel "$WORKDIR/chroot/tmp/halal-kernel"
sudo chroot "$WORKDIR/chroot" /bin/bash -e <<'EOF'
export DEBIAN_FRONTEND=noninteractive
apt-get install -y --no-install-recommends linux-headers-amd64 make < /dev/null
KVER="$(basename /boot/vmlinuz-* | sed 's/^vmlinuz-//')"
make -C /tmp/halal-kernel KDIR="/lib/modules/$KVER/build"
install -D -m 644 /tmp/halal-kernel/lsm_halal.ko "/lib/modules/$KVER/updates/lsm_halal.ko"
depmod "$KVER"
echo lsm_halal > /etc/modules-load.d/halal.conf
rm -rf /tmp/halal-kernel
apt-get purge -y --autoremove linux-headers-amd64 make < /dev/null
EOF

# 4. Build Rust-based System Daemons (fail build if any daemon fails to compile)
echo "[4/8] Compiling Rust Daemons (halaldm, halalpkg, halal-security, safa-browser, halalfs, halal-runtime)..."
(cd ../display-manager && cargo build --release)
(cd ../package-manager && cargo build --release)
(cd ../security && cargo build --release)
(cd ../browser && cargo build --release)
(cd ../filesystems && cargo build --release)
(cd ../runtime && cargo build --release)

sudo mkdir -p "$WORKDIR/chroot/usr/local/bin"
sudo mkdir -p "$WORKDIR/chroot/etc/halalguard"
sudo mkdir -p "$WORKDIR/chroot/var/lib/halal-os"

[ -f ../display-manager/target/release/halaldm ] && sudo cp ../display-manager/target/release/halaldm "$WORKDIR/chroot/usr/local/bin/"
[ -f ../package-manager/target/release/halalpkg ] && sudo cp ../package-manager/target/release/halalpkg "$WORKDIR/chroot/usr/local/bin/"
[ -f ../security/target/release/halal-security ] && sudo cp ../security/target/release/halal-security "$WORKDIR/chroot/usr/local/bin/"
[ -f ../browser/target/release/safa-browser ] && sudo cp ../browser/target/release/safa-browser "$WORKDIR/chroot/usr/local/bin/"
[ -f ../filesystems/target/release/halalfs ] && sudo cp ../filesystems/target/release/halalfs "$WORKDIR/chroot/usr/local/bin/"
[ -f ../runtime/target/release/halal-runtime ] && sudo cp ../runtime/target/release/halal-runtime "$WORKDIR/chroot/usr/local/bin/"
[ -f ../security/rules.yara ] && sudo cp ../security/rules.yara "$WORKDIR/chroot/etc/halalguard/"

# 5. Build Go Microservices (fail build if any service fails to compile)
echo "[5/8] Compiling Go microservices (cloud-orchestrator, app-store, halal-microservices)..."
(cd ../cloud && go build -o cloud-orchestrator . && go build -o halal-sync ./cmd/halal-sync)
(cd ../app-store && go build -o app-store .)
(cd ../microservices && go build -o halal-microservices .)

sudo cp ../cloud/cloud-orchestrator ../cloud/halal-sync "$WORKDIR/chroot/usr/local/bin/"
[ -f ../app-store/app-store ] && sudo cp ../app-store/app-store "$WORKDIR/chroot/usr/local/bin/"
[ -f ../microservices/halal-microservices ] && sudo cp ../microservices/halal-microservices "$WORKDIR/chroot/usr/local/bin/"

# 6. Deploy Python Local AI Engine, Islamic Suite, Editions, SDK & OS Overlays
echo "[6/8] Deploying Amina AI, Islamic Suite, Editions, Plasma/Chromium/Kernel Overlays & Web UI..."
sudo mkdir -p "$WORKDIR/chroot/usr/share/halalos/ai"
sudo mkdir -p "$WORKDIR/chroot/usr/share/halalos/islamic"
sudo mkdir -p "$WORKDIR/chroot/usr/share/halalos/editions"
sudo mkdir -p "$WORKDIR/chroot/usr/share/halalos/mobile"
sudo mkdir -p "$WORKDIR/chroot/usr/share/halalos/player"
sudo mkdir -p "$WORKDIR/chroot/usr/share/halalos/plasma"
sudo mkdir -p "$WORKDIR/chroot/usr/share/halalos/sdk"
sudo mkdir -p "$WORKDIR/chroot/usr/share/halalos/app-store"
sudo mkdir -p "$WORKDIR/chroot/usr/share/halalos/cloud"
sudo mkdir -p "$WORKDIR/chroot/usr/share/halalos/desktop"
sudo mkdir -p "$WORKDIR/chroot/etc/sysctl.d"
sudo mkdir -p "$WORKDIR/chroot/etc/chromium/policies/managed"

sudo cp -r ../ai/* "$WORKDIR/chroot/usr/share/halalos/ai/"
sudo cp -r ../islamic/* "$WORKDIR/chroot/usr/share/halalos/islamic/"
sudo cp -r ../editions/* "$WORKDIR/chroot/usr/share/halalos/editions/"
sudo cp -r ../mobile/* "$WORKDIR/chroot/usr/share/halalos/mobile/"
sudo cp -r ../player/* "$WORKDIR/chroot/usr/share/halalos/player/"
sudo cp -r ../desktop/plasma/* "$WORKDIR/chroot/usr/share/halalos/plasma/"
sudo cp -r ../sdk/* "$WORKDIR/chroot/usr/share/halalos/sdk/"
[ -f ../kernel/99-halal-hardening.sysctl.conf ] && sudo cp ../kernel/99-halal-hardening.sysctl.conf "$WORKDIR/chroot/etc/sysctl.d/"
[ -f ../browser/chromium-policy/halal_managed_policies.json ] && sudo cp ../browser/chromium-policy/halal_managed_policies.json "$WORKDIR/chroot/etc/chromium/policies/managed/halal_os.json"
sudo cp -r ../browser/extension "$WORKDIR/chroot/usr/share/halalos/browser-extension"
sudo cp -r ../browser/lists "$WORKDIR/chroot/usr/share/halalos/browser-lists"
sudo cp -r ../index.html ../index.css ../app.js ../quran.js ../system.js ../access.js ../cloud-crypto.js ../cloud.js ../amina.js ../study.js ../safa.js ../system-info.js ../start.html ../start.js ../desktop-shell.js ../sw.js ../manifest.json ../favicon.svg ../locales ../assets "$WORKDIR/chroot/usr/share/halalos/desktop/"

sudo mkdir -p "$WORKDIR/chroot/usr/share/halalos/desktop/islamic"
# Copied, not linked: an update bundle may hold no links, and squashfs stores equal files once
sudo cp -r ../islamic/data "$WORKDIR/chroot/usr/share/halalos/desktop/islamic/"
sudo install -D -m 0755 ../desktop/greeter/halal-greeter "$WORKDIR/chroot/usr/share/halalos/greeter/halal-greeter"

# Speech recognition (build_speech.sh); outside the release, so updates stay small
SPEECH="${HALAL_SPEECH_DIR:-/opt/halal-speech}"
[ -d "$SPEECH" ] || { SPEECH="$WORKDIR/speech"; ./build_speech.sh "$SPEECH"; }
sudo mkdir -p "$WORKDIR/chroot/usr/local/lib/halal-speech"
sudo cp "$SPEECH"/* "$WORKDIR/chroot/usr/local/lib/halal-speech/"
sudo ln -s ../lib/halal-speech/whisper-cli "$WORKDIR/chroot/usr/local/bin/whisper-cli"

# 7. Install Systemd Services
echo "[7/8] Installing & enabling sovereign systemd services..."
sudo mkdir -p "$WORKDIR/chroot/etc/systemd/system"
sudo cp services/*.service "$WORKDIR/chroot/etc/systemd/system/"

# Desktop session, launchers and installer configuration
sudo cp -r --no-preserve=ownership iso_root/. "$WORKDIR/chroot/"
sudo chmod 0440 "$WORKDIR/chroot/etc/sudoers.d/halal-live"
sudo chmod 0755 "$WORKDIR/chroot/usr/local/bin/"*
sudo mkdir -p "$WORKDIR/chroot/usr/share/color-schemes" "$WORKDIR/chroot/etc/calamares/branding/halalos"
sudo cp ../desktop/plasma/halal-emerald.colors "$WORKDIR/chroot/usr/share/color-schemes/HalalEmerald.colors"
sudo mkdir -p "$WORKDIR/chroot/usr/share/plasma/plasmoids"
sudo cp -r ../desktop/plasma/org.halalos.today "$WORKDIR/chroot/usr/share/plasma/plasmoids/"
sudo mkdir -p "$WORKDIR/chroot/usr/share/plasma/wallpapers"
sudo cp -r ../desktop/plasma/org.halalos.prayerwall "$WORKDIR/chroot/usr/share/plasma/wallpapers/"
sudo cp installer/calamares-config.yaml "$WORKDIR/chroot/etc/calamares/settings.conf"
sudo cp -r installer/modules "$WORKDIR/chroot/etc/calamares/"
sudo cp installer/branding/* "$WORKDIR/chroot/etc/calamares/branding/halalos/"

# Programs and data live in a versioned release, so an update can switch and go back
OS_VERSION="$(sed -n 's/^ *"version": "\([0-9.]*\)".*/\1/p' ../package.json | head -1)"
RELEASE="$WORKDIR/chroot/opt/halal-os/releases/$OS_VERSION"
sudo mkdir -p "$RELEASE/bin"
for program in halaldm halalpkg halal-security safa-browser halalfs halal-runtime cloud-orchestrator halal-sync app-store halal-microservices; do
    sudo mv "$WORKDIR/chroot/usr/local/bin/$program" "$RELEASE/bin/"
    sudo ln -s "/opt/halal-os/current/bin/$program" "$WORKDIR/chroot/usr/local/bin/$program"
done
sudo mv "$WORKDIR/chroot/usr/share/halalos" "$RELEASE/share"
if find "$RELEASE" ! -type f ! -type d | grep .; then echo "The updater takes only files and folders"; exit 1; fi
sudo ln -s /opt/halal-os/current/share "$WORKDIR/chroot/usr/share/halalos"
sudo ln -s "releases/$OS_VERSION" "$WORKDIR/chroot/opt/halal-os/current"
# Public half of the release key (docs/releasing.md); without it updates stay off
if [ -f update.pub ]; then
    sudo install -D -m 644 update.pub "$WORKDIR/chroot/etc/halal-os/update.pub"
else
    echo "WARNING: infrastructure/update.pub is missing, this ISO will refuse updates"
fi
sudo tar -C "$RELEASE" --owner=0 --group=0 -czf "$OUTDIR/halal-os-$OS_VERSION-update.tar.gz" bin share

sudo chroot "$WORKDIR/chroot" /bin/bash -e <<'EOF'
# Last, because it takes over /etc/resolv.conf, which this chroot needs for apt
apt-get update -qq
DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends systemd-resolved libnss-resolve < /dev/null
systemctl enable systemd-resolved.service
systemctl disable tor.service

# Scan what is written to /home and to new media, stop mass encryption, and look at everything once a week
halal-security --protection-install /home
halal-security --schedule-install /home --cron 'Mon 13:30'

# Daily updates from the repositories that someone adds with halalpkg repo-add
halalpkg schedule-install --root / --binary /usr/local/bin/halalpkg

systemctl enable halal-device-agent.service halal-browser-setup.service halal-ai.service halal-firewall.service halal-store.service halal-cloud.service \
    halal-microservices.service halal-shell.service halal-browser-proxy.service

# Live desktop: installer icon, and no screen lock while someone tries the system
install -d -o live -g live /home/live/Desktop /home/live/.config
install -o live -g live -m 755 /usr/share/applications/halal-installer.desktop /home/live/Desktop/
printf '[Daemon]\nAutolock=false\nLockOnResume=false\n' > /home/live/.config/kscreenlockerrc
chown live:live /home/live/.config/kscreenlockerrc

apt-get clean
rm -rf /var/lib/apt/lists/*
: > /etc/machine-id
echo halal-os > /etc/hostname
printf '127.0.0.1 localhost\n127.0.1.1 halal-os\n::1 localhost ip6-localhost ip6-loopback\n' > /etc/hosts
EOF

# Unmount before packaging, otherwise mksquashfs reads the live /proc (kcore) and hangs
sudo umount "$WORKDIR/chroot/dev" || true
sudo umount "$WORKDIR/chroot/proc" || true
sudo umount "$WORKDIR/chroot/sys" || true

# 8. Squashfs & GRUB Hybrid ISO Generation
echo "[8/8] Packaging squashfs filesystem and generating bootable ISO image..."
sudo mksquashfs "$WORKDIR/chroot" "$WORKDIR/iso/live/filesystem.squashfs" -noappend -comp zstd

# Copy Kernel & Initrd files to ISO partition
sudo cp "$WORKDIR/chroot/boot/vmlinuz-"* "$WORKDIR/iso/boot/vmlinuz"
sudo cp "$WORKDIR/chroot/boot/initrd.img-"* "$WORKDIR/iso/boot/initrd"

# The same hardening as the installed system (installer/modules/grubcfg.conf)
HARDENING="init_on_alloc=1 init_on_free=1 slab_nomerge page_alloc.shuffle=1 randomize_kstack_offset=on vsyscall=none"

# Configure GRUB bootloader configurations with Islamic Greetings
cat <<EOF > "$WORKDIR/iso/boot/grub/grub.cfg"
set default=0
set timeout=5

menuentry "☪ Launch Halal OS v2.0 (Bismillah - Sovereign Mode)" {
    linux /boot/vmlinuz boot=live quiet splash apparmor=1 security=apparmor $HARDENING console=ttyS0,115200 console=tty0
    initrd /boot/initrd
}

menuentry "☪ Launch Halal OS v2.0 (Safe Mode - Fail-Safe Graphics)" {
    linux /boot/vmlinuz boot=live nomodeset apparmor=1 security=apparmor $HARDENING console=ttyS0,115200 console=tty0
    initrd /boot/initrd
}

menuentry "☪ Launch Halal OS v2.0 (Ramdisk - 100% In-Memory Transient)" {
    linux /boot/vmlinuz boot=live toram quiet splash apparmor=1 security=apparmor $HARDENING console=ttyS0,115200 console=tty0
    initrd /boot/initrd
}
EOF

# Create the bootable hybrid ISO with Debian's signed shim and GRUB from the image itself
SIGNED="$WORKDIR/signed"
mkdir -p "$SIGNED"
cp "$WORKDIR"/chroot/usr/lib/shim/*.efi.signed "$WORKDIR"/chroot/usr/lib/grub/x86_64-efi-signed/gcdx64.efi.signed "$SIGNED/"
./make_iso.sh "$WORKDIR/iso" "$OUTDIR/$ISO_NAME" "$SIGNED"

echo "================================================================="
echo "✅ Success: Bootable Halal OS ISO generated at $OUTDIR/$ISO_NAME"
echo "================================================================="
