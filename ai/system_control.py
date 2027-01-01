#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
A short list of desktop actions for Amina: volume, brightness, screen lock and Wi-Fi.
Each action maps to fixed arguments of an installed tool; nothing goes through a shell.
"""

import os
import re
import shutil
import subprocess
import sys
from typing import Dict, List, Optional, Tuple

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "islamic"))
from quran_hadith import normalize_arabic  # noqa: E402

# action -> candidate commands, first installed one wins. {n} is a checked whole number.
ACTIONS: Dict[str, List[Tuple[str, ...]]] = {
    "volume_set": [("wpctl", "set-volume", "@DEFAULT_AUDIO_SINK@", "{n}%"), ("pactl", "set-sink-volume", "@DEFAULT_SINK@", "{n}%"), ("amixer", "set", "Master", "{n}%")],
    "volume_up": [("wpctl", "set-volume", "-l", "1.0", "@DEFAULT_AUDIO_SINK@", "10%+"), ("pactl", "set-sink-volume", "@DEFAULT_SINK@", "+10%"), ("amixer", "set", "Master", "10%+")],
    "volume_down": [("wpctl", "set-volume", "@DEFAULT_AUDIO_SINK@", "10%-"), ("pactl", "set-sink-volume", "@DEFAULT_SINK@", "-10%"), ("amixer", "set", "Master", "10%-")],
    "mute": [("wpctl", "set-mute", "@DEFAULT_AUDIO_SINK@", "1"), ("pactl", "set-sink-mute", "@DEFAULT_SINK@", "1"), ("amixer", "set", "Master", "mute")],
    "unmute": [("wpctl", "set-mute", "@DEFAULT_AUDIO_SINK@", "0"), ("pactl", "set-sink-mute", "@DEFAULT_SINK@", "0"), ("amixer", "set", "Master", "unmute")],
    "brightness_set": [("brightnessctl", "set", "{n}%")], "brightness_up": [("brightnessctl", "set", "10%+")], "brightness_down": [("brightnessctl", "set", "10%-")],
    "lock_screen": [("loginctl", "lock-session")], "wifi_on": [("nmcli", "radio", "wifi", "on")], "wifi_off": [("nmcli", "radio", "wifi", "off")],
    "bluetooth_on": [("bluetoothctl", "power", "on")], "bluetooth_off": [("bluetoothctl", "power", "off")],
}


def available() -> Dict[str, Optional[str]]:
    return {a: next((c[0] for c in commands if shutil.which(c[0])), None) for a, commands in ACTIONS.items()}


def run(action: str, value: Optional[int] = None) -> Dict[str, object]:
    if action not in ACTIONS:
        raise ValueError(f"action must be one of {sorted(ACTIONS)}")
    number = 0
    if action.endswith("_set"):
        number = int(value if value is not None else -1)
        low = 5 if action == "brightness_set" else 0  # a black screen cannot be undone by eye
        if not low <= number <= 100:
            raise ValueError(f"value must be between {low} and 100")
    if os.environ.get("HALAL_ACTIONS") == "session":
        # As a system service this process has no access to the person's sound or screen:
        # the desktop page opens this link, and halal-settings runs the action in their session
        return {"action": action, "done": None, "tool": None, "error": None, "open": f"halal-settings:do/{action}" + (f"/{number}" if action.endswith("_set") else "")}
    for command in ACTIONS[action]:
        binary = shutil.which(command[0])
        if not binary:
            continue
        try:
            done = subprocess.run([binary] + [a.format(n=number) for a in command[1:]], capture_output=True, text=True, timeout=10, check=False)
        except (OSError, subprocess.TimeoutExpired) as e:
            return {"action": action, "done": False, "tool": command[0], "error": str(e)}
        return {"action": action, "done": done.returncode == 0, "tool": command[0], "error": done.stderr.strip()[:300] or None if done.returncode else None}
    return {"action": action, "done": False, "tool": None, "error": "none of these tools is installed: " + ", ".join(c[0] for c in ACTIONS[action])}


_TOPICS = (("volume", ("volume", "sound", "الصوت")), ("brightness", ("brightness", "السطوع", "الاضاءه", "سطوع")), ("wifi", ("wifi", "wi-fi", "واي فاي", "الوايفاي")), ("bluetooth", ("bluetooth", "بلوتوث")))
_UP = ("raise", "increase", "turn up", "louder", "brighter", "ارفع", "زود", "علي الصوت", "علي صوت")
_DOWN = ("lower", "decrease", "turn down", "quieter", "dim", "اخفض", "قلل", "وطي", "خفض")


def parse(sentence: str) -> Optional[Tuple[str, Optional[int]]]:
    """Turn a sentence into (action, value), or None when it is not about one of these."""
    text = normalize_arabic(sentence) + " "
    if any(p in text for p in ("lock the screen", "lock screen", "اقفل الشاشه", "قفل الشاشه")):
        return "lock_screen", None
    if re.search(r"\bunmute\b", text) or "الغ كتم" in text or "الغاء كتم" in text:
        return "unmute", None
    if re.search(r"\bmute\b", text) or "اكتم الصوت" in text or "كتم الصوت" in text:
        return "mute", None
    topic = next((t for t, words in _TOPICS if any(w in text for w in words)), None)
    if topic is None:
        return None
    if topic in ("wifi", "bluetooth"):
        if any(w in text for w in ("turn off", "disable", "اقفل", "اطفي", "عطل", "اوقف")):
            return f"{topic}_off", None
        return (f"{topic}_on", None) if any(w in text for w in ("turn on", "enable", "شغل", "افتح", "فعل")) else None
    number = re.search(r"\d+", text.translate(str.maketrans("٠١٢٣٤٥٦٧٨٩", "0123456789")))
    if number:
        return f"{topic}_set", int(number.group())
    if any(w in text for w in _UP):
        return f"{topic}_up", None
    return (f"{topic}_down", None) if any(w in text for w in _DOWN) else None


if __name__ == "__main__":  # system_control.py ACTION [VALUE]
    try:
        outcome = run(sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else None)
    except (IndexError, ValueError) as e:
        sys.exit(str(e))
    sys.exit(None if outcome["done"] else str(outcome["error"]))
