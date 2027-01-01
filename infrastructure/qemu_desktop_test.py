#!/usr/bin/env python3
"""☪ Halal OS - desktop and disk-install test in QEMU.

1. Boots the ISO and checks the live desktop, the Halal OS window, the browser and the services.
2. Installs to an empty virtual disk by pressing keys in the real installer window.
3. Boots that disk without the ISO, checks nothing live-only was left, and logs in on the login screen.

Usage: qemu_desktop_test.py <iso> [--firmware bios|uefi] [--out <dir>] [--log-screenshots]

It runs checks in the guest through qemu-guest-agent. --log-screenshots also prints each
screenshot as base64 JPEG (needs ImageMagick), for places where files cannot be downloaded.
"""
import argparse
import base64
import json
import os
import shutil
import socket
import subprocess
import sys
import time
from pathlib import Path

USER, PASSWORD = "tester", "bismillah2026"
SERVICES = ["halal-ai", "halal-firewall", "halal-store", "halal-cloud", "halal-microservices",
            "halal-shell", "halal-browser-proxy", "lightdm"]
SHELL_TITLE = "Halal OS - Privacy First"
# Firmware that refuses programs without a known signature, with Microsoft's keys as on a bought computer
OVMF = ("/usr/share/OVMF/OVMF_CODE_4M.secboot.fd", "/usr/share/OVMF/OVMF_VARS_4M.ms.fd")


class Failed(Exception):
    pass


class JsonSocket:
    """One-request-at-a-time JSON client, for both QMP and the guest agent."""

    def __init__(self, path):
        self.path, self.sock = path, None

    def call(self, command, arguments=None, timeout=20):
        if not self.sock:
            self.sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
            self.sock.connect(str(self.path))
            self.buffer = b""
        self.sock.settimeout(timeout)
        try:
            self.sock.sendall(json.dumps({"execute": command, "arguments": arguments or {}}).encode() + b"\n")
            while True:
                while b"\n" not in self.buffer:
                    chunk = self.sock.recv(65536)
                    if not chunk:
                        raise OSError("connection closed")
                    self.buffer += chunk
                line, self.buffer = self.buffer.split(b"\n", 1)
                reply = json.loads(line)
                if "error" in reply:
                    raise Failed(f"{command}: {reply['error']}")
                if "return" in reply:
                    return reply["return"]
        except OSError:
            self.sock.close()
            self.sock = None
            raise


# The harmless EICAR test file, split here so that no scanner takes this script for it
EICAR = "printf '%s%s' 'X5O!P%@AP[4\\PZX54(P^)7CC)7}$EICAR-STANDARD-' 'ANTIVIRUS-TEST-FILE!$H+H*' > "


class Machine:
    def __init__(self, name, opts, disk, iso=None):
        self.name, self.opts, self.shots, self.failures = name, opts, 0, []
        run = opts.out / name
        shutil.rmtree(run, ignore_errors=True)
        run.mkdir(parents=True)
        self.run = run
        args = ["qemu-system-x86_64", "-m", "4096", "-smp", "2", "-display", "none", "-vga", "std",
                "-serial", f"file:{run}/serial.log", "-qmp", f"unix:{run}/qmp,server,nowait",
                "-chardev", f"socket,path={run}/qga,server=on,wait=off,id=qga", "-device", "virtio-serial",
                "-device", "virtserialport,chardev=qga,name=org.qemu.guest_agent.0",
                "-drive", f"file={disk},format=qcow2,if=virtio", "-nic", "user,model=virtio-net-pci", "-device", "qemu-xhci,id=usb"]
        if os.access("/dev/kvm", os.R_OK | os.W_OK):
            args += ["-enable-kvm", "-cpu", "host"]
        if opts.firmware == "uefi":
            code, variables = OVMF
            saved = opts.out / "uefi-vars.fd"
            if iso:
                shutil.copy(variables, saved)  # the installed system keeps the boot entry it wrote
            args += ["-machine", "q35,smm=on", "-global", "driver=cfi.pflash01,property=secure,value=on",
                     "-drive", f"if=pflash,format=raw,readonly=on,file={code}", "-drive", f"if=pflash,format=raw,file={saved}"]
        if iso:
            args += ["-cdrom", str(iso), "-boot", "d"]
        self.proc = subprocess.Popen(args)
        self.qmp, self.agent = JsonSocket(run / "qmp"), JsonSocket(run / "qga")
        self.wait("QEMU to start", lambda: self.qmp.call("qmp_capabilities") is not None, 20)
        self.wait("the guest agent", lambda: self.agent.call("guest-ping", timeout=5) is not None, opts.timeout)

    def wait(self, what, check, timeout=120):
        """Polls until check() is truthy; a refused or lost connection counts as not yet."""
        start = time.time()
        while time.time() - start < timeout:
            if self.proc.poll() is not None:
                raise Failed(f"QEMU exited while waiting for {what}")
            try:
                result = check()
                if result:
                    print(f"  ✔ {what} ({time.time() - start:.0f}s)", flush=True)
                    return result
            except OSError:
                pass
            time.sleep(2)
        raise Failed(f"timed out after {timeout}s waiting for {what}")

    def sh(self, command, user=None):
        """Runs a shell command in the guest and returns (exit code, output)."""
        argv = ["-c", command]
        path = "/bin/bash"
        if user:
            path, argv = "/usr/sbin/runuser", ["-u", user, "--", "env", "DISPLAY=:0", "XDG_RUNTIME_DIR=/run/user/1000", f"XAUTHORITY=/home/{user}/.Xauthority",
                                               f"HOME=/home/{user}", "/bin/bash", "-c", command]
        pid = self.agent.call("guest-exec", {"path": path, "arg": argv, "capture-output": True})["pid"]
        deadline = time.time() + 60
        while time.time() < deadline:
            status = self.agent.call("guest-exec-status", {"pid": pid})
            if status["exited"]:
                out = b"".join(base64.b64decode(status.get(k, "")) for k in ("out-data", "err-data"))
                return status.get("exitcode", -1), out.decode(errors="replace").strip()
            time.sleep(0.3)
        raise Failed(f"guest command did not finish: {command}")

    def ok(self, what, command, user=None):
        code, out = self.sh(command, user)
        if code != 0:
            self.fail(f"{what}: exit {code}: {out}")
        else:
            print(f"  ✔ {what}", flush=True)

    def fail(self, text):
        """Keeps a failure and goes on, so that one run shows them all."""
        self.failures.append(text)
        print(f"  ✖ {text}", flush=True)

    def window(self, title, user, timeout=180):
        self.wait(f"window “{title}”", lambda: title in self.sh("xwininfo -root -tree", user)[1], timeout)

    def screenshot(self, label):
        self.shots += 1
        path = self.run / f"{self.shots:02d}-{label}.png"
        ppm = path.with_suffix(".ppm")
        self.qmp.call("screendump", {"filename": str(ppm)})  # QEMU before 7.1 writes only PPM
        subprocess.run(["convert", str(ppm), str(path)], check=True)
        ppm.unlink()
        if self.opts.log_screenshots:
            jpg = subprocess.run(["convert", str(path), "-resize", "1000x", "-quality", "45", "jpg:-"],
                                 stdout=subprocess.PIPE, check=True).stdout
            print(f"SCREENSHOT {self.opts.firmware}-{self.name}-{path.stem} {base64.b64encode(jpg).decode()}", flush=True)

    def key(self, *names):
        self.qmp.call("send-key", {"keys": [{"type": "qcode", "data": n} for n in names]})
        time.sleep(0.25)

    def type(self, text):
        for char in text:
            self.key(char)

    def check_services(self):
        for name in SERVICES:
            self.wait(f"{name} active", lambda: self.sh(f"systemctl is-active {name}")[1] == "active", 90)
        for port, path in ((3000, "/"), (8080, "/health"), (8082, "/health"), (8084, "/health"), (8088, "/health")):
            self.wait(f"port {port} answers", lambda: self.sh(f"curl -fsS -o /dev/null http://127.0.0.1:{port}{path}")[0] == 0, 60)
        if self.opts.firmware == "uefi":
            self.ok("started with Secure Boot", "mokutil --sb-state | grep -q 'SecureBoot enabled'")
            # Secure Boot takes only modules signed with a key the computer knows; the firewall works without ours
            self.ok("an unsigned kernel module is refused", "! grep -q '^lsm_halal' /proc/modules")
        else:
            self.ok("the halal kernel module blocks an address",
                    "S=/sys/kernel/security/halal_lsm; ip addr add 10.99.99.1/32 dev lo; "
                    "B=$(grep -oP 'blocked_v4=\\K.*' $S/stats); echo 10.99.99.1 > $S/blocked_ips; "
                    "! curl -m 2 -s http://10.99.99.1:3000/ >/dev/null; [ $(grep -oP 'blocked_v4=\\K.*' $S/stats) -gt $B ]")
        self.ok("the firewall rules are loaded", "nft list table inet halal_filter | grep -q 'hook output'")
        self.ok("filtering proxy forwards requests", "curl -fsS -o /dev/null --noproxy '' -x http://127.0.0.1:8888 http://127.0.0.1:3000/")

    def check_desktop(self, user):
        self.wait(f"Plasma desktop of {user}", lambda: self.sh(f"pgrep -u {user} -x plasmashell")[0] == 0, 180)
        self.window(SHELL_TITLE, user)

    def ask_kernel(self):
        """The guest answers nothing: the kernel can still print its memory and stuck tasks to the serial console."""
        try:
            print(f"--- QEMU: {self.qmp.call('query-status')}", file=sys.stderr)
            for letter in "8mwl":
                self.key("alt", "sysrq", letter)
                time.sleep(3)
        except (OSError, Failed) as e:
            print(f"--- no answer from QEMU: {e}", file=sys.stderr)

    def diagnose(self):
        for command in ("systemctl --failed --no-legend; cat /opt/halal-os/last-result.json", "journalctl -b -p warning --no-pager | tail -n 40",
                        "sfdisk -d /dev/vda; lsblk; free -m; grep -i -A3 'sfdisk' /home/live/.cache/calamares/session.log | tail -n 30", "tail -n 60 /home/live/.cache/calamares/session.log /root/.cache/calamares/session.log",
                        "tail -n 20 /var/log/lightdm/lightdm.log; tail -n 20 /home/*/.xsession-errors"):
            try:
                print(f"--- {command}\n{self.sh(command)[1]}", file=sys.stderr)
            except (OSError, Failed) as e:
                print(f"--- {command}: {e}", file=sys.stderr)
                self.ask_kernel()
                break
        if self.proc.poll() is None:
            self.screenshot("failure")

    def power_off(self):
        self.sh("systemd-run --on-active=1 systemctl poweroff")
        try:
            self.proc.wait(120)
        except subprocess.TimeoutExpired:
            raise Failed("the system did not power off")


def test_live(vm):
    vm.check_desktop("live")
    vm.check_services()
    time.sleep(8)  # let the page finish drawing
    vm.screenshot("live-desktop")
    vm.ok("a browser window can open", "nohup chromium --new-window http://127.0.0.1:3000/manifest.json >/dev/null 2>&1 &", "live")
    vm.window("manifest.json", "live", 60)


def test_privacy_network(vm):
    """DNS over TLS, Tor through the Safa proxy, a WireGuard tunnel and the signed extension."""
    vm.wait("names are looked up over TLS", lambda: vm.sh("resolvectl query --cache=no debian.org")[1].find("encrypted transport: yes") > 0, 60)
    vm.ok("Tor is off until someone asks for it", "! systemctl is-active tor")
    vm.ok("the proxy turns Tor on", "curl -fsS -X POST -d '{\"on\":true}' http://127.0.0.1:8888/safa/tor | grep -q '\"tor\":true'")
    vm.wait("a page opens through Tor", lambda: '"IsTor":true' in vm.sh(
        "curl -sS -m 60 --noproxy '' -x http://127.0.0.1:8888 https://check.torproject.org/api/ip")[1], 300)
    vm.ok("the proxy turns Tor off", "curl -fsS -X POST -d '{\"on\":false}' http://127.0.0.1:8888/safa/tor | grep -q '\"tor\":false' && sleep 2 && ! systemctl is-active tor")
    vm.ok("a WireGuard file becomes a VPN connection", """set -e
        KEY=$(head -c 32 /dev/urandom | base64); PEER=$(head -c 32 /dev/urandom | base64)
        printf '[Interface]\nPrivateKey = %s\nAddress = 10.77.0.2/32\n[Peer]\nPublicKey = %s\nAllowedIPs = 10.77.0.0/24\nEndpoint = 192.0.2.1:51820\n' "$KEY" "$PEER" > /tmp/halalvpn.conf
        nmcli connection import type wireguard file /tmp/halalvpn.conf
        nmcli -w 20 connection up halalvpn || nmcli connection show --active | grep -q halalvpn
        ip -d link show halalvpn | grep -q wireguard; ip route | grep -q '10.77.0.0/24 dev halalvpn'
        nmcli connection delete halalvpn; rm /tmp/halalvpn.conf""")
    vm.wait("Chromium installed the signed Safa extension", lambda: vm.sh(
        "ID=$(grep -o '[a-p]\\{32\\}' /etc/halal-os/browser.env); [ -n \"$ID\" ] && ls -d /home/live/.config/chromium/Default/Extensions/$ID/*")[0] == 0, 90)


def test_assistant(vm):
    """Notifications and actions have to reach the desktop of the person, not only the service."""
    vm.ok("prayer reminders wait in the session", "pgrep -u live -f 'reminders.py --watch'")
    vm.ok("the volume follows a spoken command", "curl -fsS -d '{\"text\":\"set the volume to 40\",\"push_to_talk\":true}' http://127.0.0.1:8088/api/v1/voice/command | grep -q 'halal-settings:do/volume_set/40'")
    vm.ok("the session carries the action out", "halal-settings halal-settings:do/volume_set/40 && wpctl get-volume @DEFAULT_AUDIO_SINK@ | grep -q 0.40 && ! halal-settings halal-settings:do/reboot", "live")
    vm.ok("speech becomes sound", "curl -fsS -d '{\"text\":\"السلام عليكم\"}' http://127.0.0.1:8088/api/v1/voice/synthesize | head -c 4 | grep -q RIFF")
    vm.ok("spoken English and Arabic are understood", "set -e; cd /tmp; export HALAL_WHISPER_CPP_MODEL=/usr/local/lib/halal-speech/ggml-base-q5_1.bin; "
          "espeak-ng -v en-us -s 130 -w a.wav 'open the file manager'; espeak-ng -v ar -s 120 -w b.wav 'السلام عليكم ورحمة الله'; "
          "hear() { python3 -c 'import base64,json,sys; print(json.dumps({\"audio\": base64.b64encode(open(sys.argv[1],\"rb\").read()).decode()}))' $1 | curl -fsS -d @- http://127.0.0.1:8088/api/v1/voice/transcribe; }; "
          "hear a.wav | tee /dev/stderr | grep -qi 'file manager'; hear b.wav | tee /dev/stderr | grep -q '\\\\u06\\|[ا-ي]'")
    vm.ok("the whole Quran is served", "curl -fsS 'http://127.0.0.1:8088/api/v1/quran/surah?id=114&lang=en' | grep -q '\"ayahs\"'")
    vm.ok("the management server starts", "systemctl start halal-management && sleep 2 && curl -fsS http://127.0.0.1:8095/health | grep -q healthy; systemctl stop halal-management")


def test_desktop_parts(vm):
    """Widget, lock screen, touch keyboard, screen sharing and the kernel's own protection."""
    vm.wait("the Today widget on the desktop and in the panel", lambda: vm.sh("grep -c 'plugin=org.halalos.today' /home/live/.config/plasma-org.kde.plasma.desktop-appletsrc", "live")[1].strip() == "2", 60)
    vm.screenshot("widget")
    vm.sh("nohup $(find /usr/lib -name kscreenlocker_greet) --testing >/tmp/lock.log 2>&1 &", "live")
    vm.wait("the lock screen", lambda: vm.sh("pgrep -f 'kscreenlocker_greet'")[0] == 0, 20)
    time.sleep(8)
    vm.screenshot("lock")
    vm.ok("the lock screen has its prayer times", "! grep -i 'prayerwall.*error\\|error.*prayerwall' /tmp/lock.log; pkill -f kscreenlocker_greet")
    vm.ok("updates are scheduled", "systemctl is-active halalpkg-update.timer apt-daily-upgrade.timer && systemctl start halalpkg-update.service")
    for page, program in (("screen-keyboard", "onboard"), ("share-screen", "krfb")):
        vm.sh(f"nohup halal-settings halal-settings:{page} >/dev/null 2>&1 &", "live")
        vm.wait(f"{program} starts", lambda p=program: vm.sh(f"pgrep -u live -f {p}")[0] == 0, 30)
        vm.sh(f"pkill -u live -f {program}")
    vm.ok("the kernel runs hardened", "grep -q 'init_on_alloc=1.*slab_nomerge' /proc/cmdline && [ $(cat /proc/sys/kernel/unprivileged_bpf_disabled) != 0 ] && [ $(cat /proc/sys/kernel/kptr_restrict) = 2 ] && ! modprobe dccp 2>/dev/null")
    vm.ok("the network card's own address stays private", "D=$(nmcli -t -f DEVICE,TYPE device | grep ':ethernet$' | head -1 | cut -d: -f1); [ \"$(cat /sys/class/net/$D/address)\" != 52:54:00:12:34:56 ]")


def test_protection(vm):
    """Malware, mass encryption and sandboxed apps on the real kernel."""
    vm.ok("the scanner and the ransomware guard run", "systemctl is-active halalguard-realtime halalguard-ransomware halalguard-scan.timer")
    vm.sh(EICAR + "/home/live/eicar.com", "live")
    vm.wait("malware is taken away as soon as it is written", lambda: vm.sh("[ ! -e /home/live/eicar.com ] && ls /var/lib/halal-security/quarantine | grep -q .")[0] == 0, 30)
    vm.sh("mkdir /home/live/papers; (for i in $(seq 400); do head -c 4000 /dev/urandom > /home/live/papers/$i; sleep 0.02; done) >/dev/null 2>&1 &", "live")
    vm.wait("a program that encrypts many files is stopped", lambda: "mass-encryption" in vm.sh("journalctl -u halalguard-ransomware -o cat")[1], 30)
    vm.sh("pkill -KILL -u live -f 'seq 400|urandom'; kill -KILL $(ps -u live -o pid=,stat= | awk '$2 ~ /^T/ {print $1}'); rm -rf /home/live/papers")
    vm.ok("the browser was left alone", "pgrep -u live chromium >/dev/null && ! ps -u live -o stat=,comm= | grep '^T.*chrom'")
    found = "halalguard-scan -o cat | grep -q /home/live/old.com"
    vm.ok("the scheduled scan finds what was there before", f"set -e; systemctl stop halalguard-realtime; {EICAR}/home/live/old.com; systemctl start halalguard-scan; journalctl --sync; journalctl -u {found}; "
          "rm /home/live/old.com; systemctl start halalguard-realtime")
    stick = vm.run / "usb.img"
    with open(stick, "wb") as image:
        image.truncate(32 << 20)
    vm.qmp.call("blockdev-add", {"driver": "raw", "node-name": "stick", "file": {"driver": "file", "filename": str(stick)}})
    vm.qmp.call("device_add", {"driver": "usb-storage", "id": "stick", "bus": "usb.0", "drive": "stick"})
    vm.wait("a USB stick is plugged in", lambda: vm.sh("ls /dev/disk/by-id/usb-QEMU*")[0] == 0, 30)
    vm.ok("the stick holds malware", f"set -e; D=$(ls /dev/disk/by-id/usb-QEMU* | head -1); mkdir -p /mnt/stick; mkfs.vfat -I $D; mount $D /mnt/stick; {EICAR}/mnt/stick/game.exe; umount /mnt/stick; mount $D /mnt/stick")
    vm.wait("malware on the stick is taken away", lambda: vm.sh("[ ! -e /mnt/stick/game.exe ] && journalctl -u halalguard-realtime -o cat | grep -q /mnt/stick/game.exe")[0] == 0, 30)
    vm.sh("umount /mnt/stick")
    vm.ok("apps can be isolated here", "halal-runtime --sandbox-probe", "live")


def test_store(vm):
    """Installs and removes a real Debian package through the store's own service."""
    def job(action, channel=""):
        vm.ok(f"the store accepts {action} {channel}", f"curl -fsS -X POST -d '{{\"app_id\":\"keepassxc\",\"channel\":\"{channel}\"}}' "
              f"http://127.0.0.1:8080/api/v1/{action} | python3 -c 'import json,sys; print(json.load(sys.stdin)[\"data\"][\"id\"])' > /tmp/job")

        def ended():
            reply = vm.sh("curl -fsS http://127.0.0.1:8080/api/v1/jobs/$(cat /tmp/job)")[1]
            if '"state":"failed"' in reply:
                raise Failed(f"store {action}: {reply}")
            return '"state":"done"' in reply

        vm.wait(f"the store to {action} KeePassXC", ended, 600)

    job("install")
    vm.ok("KeePassXC runs", "keepassxc --version", "live")
    job("uninstall")
    vm.ok("KeePassXC is gone", "! command -v keepassxc")
    job("install", "beta")
    vm.ok("a test version comes from the backports", "set -e; keepassxc --version; P=$(apt-cache policy); echo \"$P\" | grep -q bookworm-backports; "
          "I=$(dpkg-query -Wf '${Version}' keepassxc); N=$(apt-cache madison keepassxc | grep backports | head -1 | cut -d'|' -f2 | tr -d ' '); echo \"installed $I, backports $N\"; [ -z \"$N\" ] || [ \"$I\" = \"$N\" ]", "live")
    job("uninstall")
    vm.ok("the store may start no other unit", "! runuser -u halal -- systemctl --no-ask-password start ssh.service halal-store-install@..service 2>/dev/null")


def test_update(vm):
    """Signs a release with a throwaway key, updates to it over HTTP and rolls back."""
    vm.ok("a signed test release is served", """set -e
        mkdir -p /tmp/site /etc/halal-os /run/systemd/system/halal-microservices.service.d
        cd /tmp/site
        halal-microservices -generate-update-key /tmp/release.key > /etc/halal-os/update.pub
        tar -C /opt/halal-os/current/ -czf bundle.tar.gz bin share
        halal-microservices -sign-release bundle.tar.gz -key /tmp/release.key -release-version 99.0.0 > release.json
        printf '[Service]\\nEnvironment=HALAL_UPDATE_URL=http://127.0.0.1:8999/release.json\\n' > /run/systemd/system/halal-microservices.service.d/test.conf
        systemctl daemon-reload
        systemctl restart halal-microservices
        systemd-run --unit=test-site -p WorkingDirectory=/tmp/site python3 -m http.server 8999 --bind 127.0.0.1""")
    before = vm.sh("basename $(readlink /opt/halal-os/current)")[1]
    for action, version in (("apply", "99.0.0"), ("rollback", before)):
        vm.wait(f"the updater accepts {action}", lambda: vm.sh(
            "curl -fsS -X POST -H \"Authorization: Bearer $(cat /var/lib/halal-os/microservices/updater/admin.token)\" "
            f"http://127.0.0.1:8084/api/v1/updates/{action}")[0] == 0, 60)
        vm.wait(f"Halal OS {version} after {action}", lambda: (
            f'"current_version":"{version}"' in vm.sh("curl -fsS http://127.0.0.1:8084/api/v1/updates/status")[1].replace(" ", "")
            and '"error"' not in vm.sh("cat /opt/halal-os/last-result.json")[1]
            and vm.sh("systemctl is-active halal-update@99.0.0 halal-update-rollback | grep -q activating")[0] != 0), 180)
    vm.sh("systemctl stop test-site; rm -rf /etc/halal-os/update.pub /tmp/release.key /tmp/site /opt/halal-os/releases/99.0.0 /opt/halal-os/previous")
    vm.check_services()


def install(vm):
    vm.check_desktop("live")
    vm.sh("echo 1 > /proc/sys/kernel/sysrq")  # lets ask_kernel() print memory and stuck tasks
    vm.ok("compressed swap is on", "swapon --show=NAME --noheadings | grep -q zram")
    # The shipped installer preselects nothing; only this test picks "erase disk" in advance
    vm.ok("test preselects the empty disk", "sed -i 's/^initialPartitioningChoice: .*/initialPartitioningChoice: erase/' /etc/calamares/modules/partition.conf")
    vm.sh("nohup /usr/local/bin/halal-install >/tmp/installer.log 2>&1 &", "live")
    vm.window("Halal OS Installer", "live", 90)
    time.sleep(10)
    for page in ("welcome", "location", "keyboard", "partition"):
        vm.screenshot(page)
        vm.key("alt", "n")
        time.sleep(6)
    vm.type(USER)
    for field in ("login", "hostname"):
        vm.key("tab")
    for field in ("password", "repeat"):
        vm.key("tab")
        vm.type(PASSWORD)
    time.sleep(3)
    vm.screenshot("user")
    vm.key("alt", "n")
    time.sleep(4)
    vm.screenshot("summary")
    vm.key("alt", "i")
    time.sleep(3)
    vm.screenshot("confirm")
    vm.key("alt", "i")

    log = "cat /home/live/.cache/calamares/session.log /root/.cache/calamares/session.log 2>/dev/null"
    vm.wait("the installer to start copying", lambda: vm.sh("findmnt -rno TARGET | grep -q /tmp/calamares-root")[0] == 0, 120)
    time.sleep(20)
    vm.screenshot("installing")

    started = changed = time.time()
    job = ""

    def finished():
        nonlocal changed, job
        now = vm.sh(f"({log}) | grep -o 'Starting job.*' | tail -n 1")[1]
        if now != job:
            job, changed = now, time.time()
            print(f"    {changed - started:.0f}s: {job}", flush=True)
        if vm.sh(f"({log}) | grep -q 'Installation failed'")[0] == 0:
            raise Failed("the installer reported a failure")
        if time.time() - changed > 300:
            print(vm.sh("ps axfww -o pid,stat,wchan:25,etime,args | grep -v ' \\[' | grep -A40 '[c]alamares'; findmnt -R /tmp/calamares-root*; cat /tmp/installer.log | tail -n 20")[1], file=sys.stderr)
            raise Failed(f"the installer stands still: {job}")
        return vm.sh(f"({log}) | grep -q 'completion: succeeded'")[0] == 0

    vm.wait("the installer to finish", finished, vm.opts.timeout * 2)
    time.sleep(5)
    vm.screenshot("finished")
    vm.sh("pkill -x calamares")
    vm.wait("the new system is let go", lambda: vm.sh("findmnt -rno TARGET | grep -q /tmp/calamares-root")[0] != 0, 30)


def test_installed(vm):
    vm.ok("runs from the disk", "findmnt -no SOURCE / | grep -q ^/dev/vda && [ ! -e /run/live ]")
    vm.ok("the disk is Btrfs with compression and subvolumes", "findmnt -no FSTYPE,OPTIONS / | grep 'btrfs.*compress=zstd' | grep -q 'subvol=/@' && findmnt -no OPTIONS /home | grep -q 'subvol=/@home'")
    vm.ok("a snapshot can be made and its change undone", "set -e; echo before > /etc/halal-test; N=$(snapper --no-dbus -c root create -p); echo after > /etc/halal-test; "
          "snapper --no-dbus -c root undochange $N..0; grep -q before /etc/halal-test; snapper --no-dbus -c root delete $N; rm /etc/halal-test")
    vm.ok("the homes are snapshotted every day", "systemctl is-active halalfs-snapshot.timer halalfs-scrub.timer && systemctl start halalfs-snapshot && halalfs btrfs snapshots /home | grep -q .")
    vm.ok("a mirrored pair of disks repairs damage by itself", "set -e; mkdir -p /root/pair /mnt/pair; cd /root/pair; truncate -s 300M a b; A=$(losetup -f --show a); B=$(losetup -f --show b); "
          "halalfs btrfs create $A $B --raid1; mount $A /mnt/pair; yes halal-os-mirror | head -c 20000000 > /mnt/pair/file; sync; sha256sum /mnt/pair/file > sum; umount /mnt/pair; "
          "AT=$(grep -abo -m1 halal-os-mirror a | head -1 | cut -d: -f1); dd if=/dev/urandom of=$A bs=4096 seek=$((AT / 4096 + 1)) count=200 conv=notrunc,fsync 2>/dev/null; "
          "btrfs device scan >/dev/null; mount $A /mnt/pair; halalfs btrfs scrub /mnt/pair; btrfs scrub status /mnt/pair | grep -i corrected; sha256sum -c sum; "
          "umount /mnt/pair; grep -abo halal-os-mirror a | wc -l > now; [ $(cat now) -gt 1100000 ]; losetup -d $A $B; rm -r /root/pair")
    vm.ok("uses the chosen firmware", "[ -d /sys/firmware/efi ]" if vm.opts.firmware == "uefi" else "[ ! -d /sys/firmware/efi ]")
    vm.ok("the new user exists and may use sudo", f"id -nG {USER} | grep -qw sudo")
    vm.ok("the live user is gone", "! id live")
    vm.ok("no live-only file is left", "! ls /etc/sudoers.d/halal-live /etc/lightdm/lightdm.conf.d/90-halal-live.conf /usr/local/bin/halal-install /usr/local/lib/halal-install /usr/sbin/sfdisk.real 2>/dev/null")
    vm.ok("live-boot and the installer are gone", "! dpkg -s live-boot 2>/dev/null | grep -q 'ok installed' && ! dpkg -s calamares 2>/dev/null | grep -q 'ok installed'")
    vm.ok("root and halal have no password", "! getent shadow root halal | grep -q ':\\$'")
    vm.check_services()
    vm.wait("the login screen", lambda: vm.sh("pgrep -f halal-greeter$")[0] == 0, 90)
    time.sleep(8)
    vm.screenshot("login")
    vm.type(PASSWORD)
    vm.key("ret")
    vm.check_desktop(USER)
    time.sleep(8)
    vm.screenshot("installed-desktop")

    vm.ok("a second person gets an account", f"useradd -m -s /bin/bash second && echo 'second:{PASSWORD}' | chpasswd")
    vm.ok("the first person steps aside", "XDG_SEAT_PATH=/org/freedesktop/DisplayManager/Seat0 dm-tool switch-to-user second", USER)
    vm.wait("the login screen for the second person", lambda: vm.sh("pgrep -f halal-greeter$")[0] == 0, 60)
    time.sleep(8)
    vm.type(PASSWORD)
    vm.key("ret")
    vm.wait("the second desktop", lambda: vm.sh("pgrep -u second -x plasmashell")[0] == 0, 120)
    vm.ok("the first desktop is still open", f"pgrep -u {USER} -x plasmashell")
    vm.screenshot("second-desktop")
    vm.ok("the second person logs out", "loginctl terminate-user second")
    vm.wait("the login screen after logging out", lambda: vm.sh("pgrep -f halal-greeter$ && ! pgrep -u second -x plasmashell")[0] == 0, 60)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("iso", type=Path)
    parser.add_argument("--firmware", choices=("bios", "uefi"), default="bios")
    parser.add_argument("--out", type=Path, default=Path("qemu-desktop"))
    parser.add_argument("--timeout", type=int, default=600, help="seconds to wait for a boot")
    parser.add_argument("--log-screenshots", action="store_true")
    opts = parser.parse_args()
    opts.out = (opts.out / opts.firmware).resolve()
    opts.out.mkdir(parents=True, exist_ok=True)
    disk = opts.out / "disk.qcow2"
    subprocess.run(["qemu-img", "create", "-q", "-f", "qcow2", str(disk), "24G"], check=True)

    failures = []
    for name, iso, steps in (("live", opts.iso.resolve(), (test_live, test_privacy_network, test_assistant, test_desktop_parts, test_protection, test_store, test_update)), ("installer", opts.iso.resolve(), (install,)), ("installed", None, (test_installed,))):
        print(f"▶ {opts.firmware}: {name} system", flush=True)
        vm = None
        try:
            vm = Machine(name, opts, disk, iso)
            for step in steps:
                try:
                    step(vm)
                except Failed as error:
                    if step is install or vm.proc.poll() is not None:
                        raise
                    vm.fail(str(error))
            if vm.failures:
                vm.diagnose()
            vm.power_off()
            failures += vm.failures
        except Failed as error:
            for text in [*(vm.failures if vm else []), error]:
                print(f"❌ {opts.firmware} {name}: {text}", file=sys.stderr)
            if vm:
                vm.diagnose()
            os.system(f"echo '--- serial console'; tail -n 250 '{opts.out}/{name}/serial.log' >&2")
            return 1
        finally:
            if vm and vm.proc.poll() is None:
                vm.proc.kill()
    disk.unlink()
    if failures:
        print(f"❌ {opts.firmware}:", *failures, sep="\n  ✖ ", file=sys.stderr)
        return 1
    print(f"✅ {opts.firmware}: desktop, browser, installer and installed system all work")
    return 0


if __name__ == "__main__":
    sys.exit(main())
