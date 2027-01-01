#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""What acceleration hardware this machine has, and whether the model server really uses it."""

import glob
import os
import shutil
import subprocess
from typing import Dict, List, Optional

VENDORS = {"0x10de": "NVIDIA", "0x1002": "AMD", "0x8086": "Intel", "0x1414": "Microsoft (virtual)", "0x1af4": "Virtio (virtual)",
           "0x15ad": "VMware (virtual)", "0x1234": "QEMU (virtual)", "0x1b36": "QEMU (virtual)"}
NPU_DRIVERS = {"intel_vpu": "Intel NPU", "amdxdna": "AMD Ryzen AI NPU", "rocket": "Rockchip NPU", "habanalabs": "Intel Gaudi", "qaic": "Qualcomm Cloud AI"}


def _read(path: str) -> str:
    try:
        with open(path, encoding="utf-8", errors="replace") as f:
            return f.read().strip()
    except OSError:
        return ""


def _driver(device: str) -> Optional[str]:
    link = os.path.join(device, "driver")
    return os.path.basename(os.path.realpath(link)) if os.path.exists(link) else None


def _nvidia() -> List[Dict[str, object]]:
    binary = shutil.which("nvidia-smi")
    if not binary:
        return []
    try:
        done = subprocess.run([binary, "--query-gpu=name,memory.total,memory.free,driver_version", "--format=csv,noheader,nounits"],
                              capture_output=True, text=True, timeout=5, check=False)
    except (OSError, subprocess.TimeoutExpired):
        return []
    rows = []
    for line in done.stdout.splitlines() if done.returncode == 0 else []:
        parts = [p.strip() for p in line.split(",")]
        if len(parts) == 4 and parts[1].isdigit():
            rows.append({"name": parts[0], "vram_mb": int(parts[1]), "vram_free_mb": int(parts[2]) if parts[2].isdigit() else None, "driver_version": parts[3]})
    return rows


def memory_bytes(root: str = "/") -> Dict[str, int]:
    out = {}
    for line in _read(os.path.join(root, "proc/meminfo")).splitlines():
        key, _, rest = line.partition(":")
        if key in ("MemTotal", "MemAvailable"):
            out["total" if key == "MemTotal" else "available"] = int(rest.split()[0]) * 1024
    return out


def detect(root: str = "/", client=None) -> Dict[str, object]:
    """
    `gpus` and `npus` list hardware the kernel reports. `in_use` comes from Ollama
    itself: the share of each loaded model that sits in GPU memory. Ollama has no
    NPU backend, so an NPU is reported as present but unused.
    """
    gpus = []
    for card in sorted(glob.glob(os.path.join(root, "sys/class/drm/card[0-9]*"))):
        device = os.path.join(card, "device")
        vendor = _read(os.path.join(device, "vendor"))
        if "-" in os.path.basename(card) or not vendor:
            continue
        vram = _read(os.path.join(device, "mem_info_vram_total"))
        name = VENDORS.get(vendor, vendor)
        gpus.append({"vendor": name, "driver": _driver(device), "vram_mb": int(vram) // 1048576 if vram.isdigit() else None, "virtual": "virtual" in name})
    nvidia = _nvidia() if root == "/" else []
    for found, info in zip([g for g in gpus if g["vendor"] == "NVIDIA"], nvidia):
        found.update(info)
    if nvidia and not any(g["vendor"] == "NVIDIA" for g in gpus):
        gpus += [{"vendor": "NVIDIA", "driver": "nvidia", "virtual": False, **n} for n in nvidia]
    npus = []
    for accel in sorted(glob.glob(os.path.join(root, "sys/class/accel/accel*"))):
        driver = _driver(os.path.join(accel, "device"))
        npus.append({"name": NPU_DRIVERS.get(driver or "", "Unknown accelerator"), "driver": driver, "used_by_ollama": False})
    compute = {"cuda": bool(nvidia), "rocm": os.path.exists(os.path.join(root, "dev/kfd"))}
    loaded, version = None, None
    if client is not None:
        version = client.version()
        if version:
            loaded = client.running()
    if loaded:
        in_use = any(m["vram_bytes"] for m in loaded)
        verdict = "Ollama is using the GPU" if in_use else "Ollama is running on the CPU"
    else:
        in_use = None  # unknown until a model is loaded
        verdict = "Ollama is not running" if version is None else "No model is loaded, so GPU use cannot be measured yet"
    return {"gpus": gpus, "npus": npus, "compute": compute, "memory": memory_bytes(root), "cpu_count": os.cpu_count(),
            "ollama_version": version, "loaded_models": loaded or [], "gpu_in_use": in_use, "npu_in_use": False, "summary": verdict}
