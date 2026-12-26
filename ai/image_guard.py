#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Halal OS — Local Image Privacy & Safety Guard (ai/image_guard.py)
Provides offline perceptual difference hashing (dHash), EXIF/GPS privacy leak
detection, metadata stripping, and basic YCbCr skin-tone exposure estimation.
Uses Pillow/NumPy when installed; falls back cleanly to basic binary header checks.
"""

import hashlib
import os
import struct
from typing import Dict, Optional

try:
    from PIL import Image  # type: ignore

    HAS_PIL = True
except Exception:
    Image = None
    HAS_PIL = False

GPS_EXIF_TAG = 34853  # 0x8825


def compute_dhash(image_path: str) -> str:
    """Compute a 64-bit perceptual difference hash (dHash) as a 16-char hex string."""
    if not os.path.isfile(image_path):
        raise FileNotFoundError(f"Image not found: {image_path}")
    if HAS_PIL:
        with Image.open(image_path) as img:
            gray = img.convert("L").resize((9, 8))
            px = list(gray.get_flattened_data() if hasattr(gray, "get_flattened_data") else gray.getdata())
            bits = 0
            for row in range(8):
                for col in range(8):
                    left = px[row * 9 + col]
                    right = px[row * 9 + col + 1]
                    bits = (bits << 1) | (1 if left > right else 0)
            return f"{bits:016x}"
    with open(image_path, "rb") as f:
        return hashlib.sha256(f.read()).hexdigest()[:16]


def _estimate_skin_ratio_ycbcr(img) -> float:
    small = img.convert("YCbCr").resize((64, 64))
    pixels = list(small.get_flattened_data() if hasattr(small, "get_flattened_data") else small.getdata())
    skin = 0
    for _, cb, cr in pixels:
        if 77 <= cb <= 127 and 133 <= cr <= 173:
            skin += 1
    return round(skin / max(1, len(pixels)), 4)


def _fallback_png_dims(data: bytes) -> Optional[tuple]:
    if data.startswith(b"\x89PNG\r\n\x1a\n") and len(data) >= 24:
        w, h = struct.unpack(">II", data[16:24])
        return (w, h)
    return None


def inspect_image(image_path: str) -> Dict[str, object]:
    """Analyze a local image for format, EXIF/GPS privacy leaks, dHash, and safety heuristics."""
    if not os.path.isfile(image_path):
        raise FileNotFoundError(f"Image not found: {image_path}")

    if HAS_PIL:
        with Image.open(image_path) as img:
            fmt = str(img.format or "UNKNOWN")
            width, height = img.size
            exif = img.getexif() if hasattr(img, "getexif") else {}
            exif_count = len(exif) if exif else 0
            has_exif = exif_count > 0
            has_gps = bool(exif and GPS_EXIF_TAG in exif)
            skin_ratio = _estimate_skin_ratio_ycbcr(img)
        dhash = compute_dhash(image_path)
    else:
        with open(image_path, "rb") as f:
            raw = f.read()
        dims = _fallback_png_dims(raw)
        fmt = "PNG" if dims else "UNKNOWN"
        width, height = dims if dims else (0, 0)
        has_exif = b"Exif\x00\x00" in raw
        has_gps = False
        exif_count = 1 if has_exif else 0
        skin_ratio = 0.0
        dhash = compute_dhash(image_path)

    privacy_risk = "HIGH" if has_gps else ("MEDIUM" if has_exif else "LOW")
    verdict = "REVIEW_RECOMMENDED" if skin_ratio >= 0.45 else "SAFE_HALAL"
    return {
        "engine": "pillow-ycbcr" if HAS_PIL else "stdlib-header-fallback",
        "path": image_path,
        "format": fmt,
        "width": width,
        "height": height,
        "dhash": dhash,
        "has_exif": has_exif,
        "exif_tags_count": exif_count,
        "has_gps_exif": has_gps,
        "skin_tone_ratio": skin_ratio,
        "privacy_risk": privacy_risk,
        "halal_safety_verdict": verdict,
        "note": "Offline heuristic only; no cloud upload performed.",
    }


def strip_exif_metadata(src_path: str, dst_path: str) -> Dict[str, object]:
    """Rewrite an image with pure pixel data, stripping all EXIF/GPS metadata."""
    if not HAS_PIL:
        raise RuntimeError("Pillow is required to strip image EXIF metadata")
    with Image.open(src_path) as img:
        data = list(img.get_flattened_data() if hasattr(img, "get_flattened_data") else img.getdata())
        clean = Image.new(img.mode, img.size)
        clean.putdata(data)
        clean.save(dst_path)
    after = inspect_image(dst_path)
    return {"stripped": not after["has_exif"], "output": dst_path, "after": after}
