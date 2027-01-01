#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Organisation name, colours, logo and texts shown on managed devices."""

import base64
import binascii
import re
from typing import Dict

from database import text_field

COLOURS = ("primary_color", "accent_color", "background_color")
TEXTS = {"organization_name": 100, "welcome_ar": 300, "welcome_en": 300, "support_email": 200}
IMAGES = {"logo": 300_000, "wallpaper": 3_000_000}
_SIGNATURES = {"image/png": b"\x89PNG\r\n\x1a\n", "image/jpeg": b"\xff\xd8\xff", "image/webp": b"RIFF"}


def _luminance(colour: str) -> float:
    parts = [int(colour[i:i + 2], 16) / 255 for i in (1, 3, 5)]
    r, g, b = (c / 12.92 if c <= 0.03928 else ((c + 0.055) / 1.055) ** 2.4 for c in parts)
    return 0.2126 * r + 0.7152 * g + 0.0722 * b


def contrast(a: str, b: str) -> float:
    high, low = sorted((_luminance(a), _luminance(b)), reverse=True)
    return (high + 0.05) / (low + 0.05)


def validate_branding(config: Dict[str, object]) -> Dict[str, object]:
    """Images are data: URLs of PNG, JPEG or WebP. SVG is refused, because it can hold scripts."""
    unknown = set(config) - set(COLOURS) - set(TEXTS) - set(IMAGES) - {"support_url"}
    if unknown:
        raise ValueError(f"unknown branding fields: {sorted(unknown)}")
    out: Dict[str, object] = {}
    for key, value in config.items():
        if key in COLOURS:
            if not re.fullmatch("#[0-9a-fA-F]{6}", str(value)):
                raise ValueError(f"{key} must look like #0f766e")
            out[key] = str(value).lower()
        elif key in TEXTS:
            out[key] = text_field(value, TEXTS[key], key)
        elif key == "support_url":
            if not re.fullmatch(r"https://[^\s\"'<>]{1,500}", str(value)):
                raise ValueError("support_url must start with https://")
            out[key] = str(value)
        else:
            match = re.fullmatch(r"data:(image/(?:png|jpeg|webp));base64,([A-Za-z0-9+/=]+)", str(value))
            try:
                data = base64.b64decode(match.group(2), validate=True) if match else b""
            except binascii.Error:
                data = b""
            if not match or not data.startswith(_SIGNATURES[match.group(1)]) or len(data) > IMAGES[key]:
                raise ValueError(f"{key} must be a PNG, JPEG or WebP data URL of at most {IMAGES[key]} bytes")
            out[key] = str(value)
    if "primary_color" in out and "background_color" in out and contrast(str(out["primary_color"]), str(out["background_color"])) < 3:
        raise ValueError("primary_color is too close to background_color to be readable")
    return out


def css_variables(config: Dict[str, object]) -> str:
    """Checked colours as CSS custom properties for the desktop."""
    checked = validate_branding(config)
    rows = [f"  --brand-{key.removesuffix('_color')}: {checked[key]};" for key in COLOURS if key in checked]
    return ":root {\n" + "\n".join(rows) + "\n}\n"
