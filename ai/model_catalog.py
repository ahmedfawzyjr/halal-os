#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Model marketplace: a short curated list of names in the public Ollama library,
joined with what is installed here. Sizes are approximate download sizes.
"""

from typing import Dict, List, Optional

GB = 1024 ** 3

# name, approx. size in GB, tasks, Arabic support, licence
_CURATED = [
    ("qwen2.5:1.5b", 1.0, ["chat", "translation"], "good", "Apache-2.0", "Small general model; runs on most laptops"),
    ("qwen2.5:7b", 4.7, ["chat", "translation", "summaries"], "good", "Apache-2.0", "Balanced general model"),
    ("qwen3:4b", 2.5, ["chat", "reasoning"], "good", "Apache-2.0", "Newer general model with a thinking mode"),
    ("llama3.2:1b", 1.3, ["chat"], "limited", "Llama 3.2 Community", "Very small assistant"),
    ("llama3.2:3b", 2.0, ["chat", "summaries"], "limited", "Llama 3.2 Community", "Small assistant"),
    ("gemma3:4b", 3.3, ["chat", "translation", "images"], "good", "Gemma Terms", "Reads text and images"),
    ("phi4-mini", 2.5, ["chat", "reasoning"], "limited", "MIT", "Small reasoning model"),
    ("mistral:7b", 4.4, ["chat", "code"], "limited", "Apache-2.0", "General model"),
    ("command-r7b-arabic", 5.1, ["chat", "translation"], "strong", "CC-BY-NC-4.0", "Tuned for Arabic; non-commercial use only"),
    ("qwen2.5-coder:1.5b", 1.0, ["code"], "limited", "Apache-2.0", "Code completion on small machines"),
    ("qwen2.5-coder:7b", 4.7, ["code"], "limited", "Apache-2.0", "Code assistant"),
    ("moondream", 1.7, ["images"], "none", "Apache-2.0", "Describes images on small machines"),
]


def marketplace(installed: Optional[List[Dict[str, object]]], memory_total: Optional[int] = None, task: str = "") -> Dict[str, object]:
    """`installed` is None when Ollama is not running: then nothing is claimed about installed models."""
    names = {str(m["name"]).removesuffix(":latest"): m for m in installed or []}
    rows = []
    for name, size, tasks, arabic, licence, about in _CURATED:
        if task and task not in tasks:
            continue
        need = int(size * 1.3 * GB)  # weights plus context and runtime
        rows.append({"name": name, "approx_size_bytes": int(size * GB), "tasks": tasks, "arabic": arabic, "license": licence, "description": about,
                     "installed": None if installed is None else name in names, "approx_memory_bytes": need,
                     "fits_in_memory": None if not memory_total else need <= memory_total * 0.8, "library_url": f"https://ollama.com/library/{name.split(':')[0]}"})
    curated = {r["name"] for r in rows}
    return {"ollama_running": installed is not None, "models": rows, "also_installed": [m for n, m in names.items() if n not in curated],
            "note": "Names come from a list shipped with Halal OS. Any other Ollama model name can be pulled as well."}
