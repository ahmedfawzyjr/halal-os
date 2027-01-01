#!/usr/bin/env python3
"""Writes the current scores ("now") into features.json. Everything not named here is 1.

0.5: partial, or never tried on what it is for. 0: absent.
"""
import json
import pathlib

PARTIAL = {
    "kernel": ["Hardware compatibility", "Driver support", "Kernel telemetry blocking"],
    "desktop": ["Quran reader widget", "Halal app indicators", "Multi-monitor", "Touchscreen"],
    "login": ["Face login", "FIDO2", "YubiKey", "Fingerprint", "Session management", "Quick user switching", "Remote desktop"],
    "security": ["USB scanning", "Scheduled scans", "VPN", "Container integration"],
    "packages": [],
    "store": ["Family sharing"],
    "browser": ["Full browser build", "VPN"],
    "ai": ["Voice assistant", "System control", "Coding assistant", "Translation", "Islamic Q&A", "Content moderation",
           "Image recognition", "Document analysis", "Email assistant", "Smart replies", "Custom training",
           "Federated learning", "Quantization", "GPU acceleration", "Wake word", "Natural language understanding",
           "Voice system control", "Quran recitation", "Prayer reminders by voice"],
    "islamic": ["Mosque finder", "Word-by-word", "Hadith translation", "Compass integration", "AR Qibla", "Charity finder"],
    "cloud": ["End-to-end encryption", "Full system backup", "Identity verification", "Voice calls", "Video calls",
              "Screen sharing", "Islamic privacy principles"],
    "storage": ["Quantum-resistant crypto"],
    "services": [],
    "infra": ["ArgoCD", "Hetzner", "DigitalOcean"],
    "editions": ["Active Directory", "Group policy", "Deployment tools", "Custom branding", "Education content filtering",
                 "Exam mode", "Education collaboration", "LMS integration", "Mobile companion"],
    "access": ["Keyboard navigation", "Eye tracking", "Locale formatting"],
}
ABSENT = {
    "desktop": ["Custom compositor"],
    "security": ["AI threat detection", "AI threat intelligence", "Snap support"],
    "store": ["In-app purchases", "Gift cards", "Subscriptions"],
    "ai": ["NPU support"],
}
# Written, but the check that proves it in the built system has not passed yet.
# Take a line out once the ISO test has shown it.
PENDING = {
    "kernel": ["Hardened kernel config"],
    "login": ["Secure boot", "Lock screen with prayer times"],
    "packages": ["Update scheduling"],
    "store": ["Beta programme"],
    "ai": ["Speech to text", "Offline voice", "Multi-language voice"],
    "storage": ["Btrfs copy-on-write", "Btrfs snapshots", "Btrfs compression", "Btrfs subvolumes", "RAID", "Self-healing"],
    "access": ["Voice control"],
}
MILESTONES = {
    "Installs to disk": 0,

    "halaldm is the login screen": 0, "ISO in a public release": 0,
    "Tested on real hardware": 0, "Independent security audit": 0,
}


def main():
    path = pathlib.Path(__file__).parent / "features.json"
    data = json.loads(path.read_text(encoding="utf-8"))
    for area in data["areas"]:
        names = {f["name"] for f in area["features"]}
        half, none = PARTIAL[area["name"]] + PENDING.get(area["name"], []), ABSENT.get(area["name"], [])
        unknown = set(half + none) - names
        if unknown:
            raise SystemExit(f"{area['name']}: unknown features {sorted(unknown)}")
        for f in area["features"]:
            f["now"] = 0.0 if f["name"] in none else 0.5 if f["name"] in half else 1.0
    for m in data["milestones"]:
        m["now"] = float(MILESTONES.get(m["name"], 1))
    path.write_text(json.dumps(data, ensure_ascii=False, indent=1), encoding="utf-8")


if __name__ == "__main__":
    main()
