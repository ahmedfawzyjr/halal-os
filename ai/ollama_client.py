#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Client for a local Ollama server: chat, streaming, model list, pull, delete, create, background jobs."""

import json
import os
import re
import threading
import time
import urllib.error
import urllib.request
import uuid
from typing import Dict, Iterator, List, Optional
from urllib.parse import urlsplit

DEFAULT_URL = "http://127.0.0.1:11434"
MODEL_NAME = re.compile(r"[A-Za-z0-9][A-Za-z0-9._\-]*(/[A-Za-z0-9._\-]+){0,4}(:[A-Za-z0-9._\-]+)?")
PARAMETERS = {"temperature": (0, 2), "top_p": (0, 1), "top_k": (0, 1000), "num_ctx": (256, 262144), "num_predict": (-2, 131072),
              "repeat_penalty": (0, 4), "seed": (0, 2 ** 31 - 1), "num_gpu": (0, 999)}
QUANT_LEVELS = ("q8_0", "q4_K_M", "q4_K_S")


class OllamaError(Exception):
    """Ollama is not reachable or refused the request."""


def model_name(value: object) -> str:
    name = str(value or "").strip()
    if len(name) > 200 or not MODEL_NAME.fullmatch(name) or ".." in name:
        raise ValueError("invalid model name")
    return name


def check_options(options: Optional[Dict[str, object]]) -> Dict[str, object]:
    out: Dict[str, object] = {}
    for key, value in (options or {}).items():
        if key not in PARAMETERS:
            raise ValueError(f"unknown parameter '{key}'; use one of {sorted(PARAMETERS)}")
        low, high = PARAMETERS[key]
        number = float(value)
        if not low <= number <= high:
            raise ValueError(f"{key} must be between {low} and {high}")
        out[key] = number if key in ("temperature", "top_p", "repeat_penalty") else int(number)
    return out


class OllamaClient:
    def __init__(self, url: Optional[str] = None):
        raw = url or os.environ.get("HALAL_OLLAMA_URL") or DEFAULT_URL
        parts = urlsplit(raw)
        if parts.scheme not in ("http", "https") or not parts.hostname:
            raise ValueError("HALAL_OLLAMA_URL must be an http(s) address")
        self.base = f"{parts.scheme}://{parts.netloc}"  # older settings held the full /api/generate path
        # A loopback server must be reached directly, never through a configured web proxy.
        self._opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))

    def _open(self, method: str, path: str, payload: Optional[Dict[str, object]] = None, timeout: float = 5.0):
        data = None if payload is None else json.dumps(payload).encode("utf-8")
        req = urllib.request.Request(self.base + path, data=data, method=method, headers={"Content-Type": "application/json"})
        try:
            return self._opener.open(req, timeout=timeout)
        except urllib.error.HTTPError as e:
            try:
                reason = json.loads(e.read(65536).decode("utf-8")).get("error", "")
            except (ValueError, AttributeError):
                reason = ""
            e.close()
            raise OllamaError(reason or f"Ollama answered with status {e.code}") from e
        except OSError as e:
            raise OllamaError("Ollama is not running") from e

    def _json(self, method: str, path: str, payload: Optional[Dict[str, object]] = None, timeout: float = 5.0) -> Dict[str, object]:
        with self._open(method, path, payload, timeout) as resp:
            body = resp.read()
        try:
            return json.loads(body.decode("utf-8")) if body.strip() else {}
        except ValueError as e:
            raise OllamaError("Ollama sent an unreadable answer") from e

    def _stream(self, method: str, path: str, payload: Dict[str, object], timeout: float) -> Iterator[Dict[str, object]]:
        with self._open(method, path, payload, timeout) as resp:
            try:
                for line in resp:
                    if line.strip():
                        item = json.loads(line.decode("utf-8"))
                        if item.get("error"):
                            raise OllamaError(str(item["error"]))
                        yield item
            except ValueError as e:
                raise OllamaError("Ollama sent an unreadable answer") from e
            except OSError as e:
                raise OllamaError("the connection to Ollama was lost") from e

    def version(self) -> Optional[str]:
        try:
            return str(self._json("GET", "/api/version", timeout=1.5).get("version", "unknown"))
        except OllamaError:
            return None

    def models(self) -> List[Dict[str, object]]:
        rows = []
        for m in self._json("GET", "/api/tags").get("models") or []:
            d = m.get("details") or {}
            rows.append({"name": m.get("name"), "size_bytes": m.get("size"), "modified_at": m.get("modified_at"), "digest": m.get("digest"),
                         "family": d.get("family"), "parameters": d.get("parameter_size"), "quantization": d.get("quantization_level")})
        return rows

    def running(self) -> List[Dict[str, object]]:
        """Loaded models and how much of each is in GPU memory."""
        rows = []
        for m in self._json("GET", "/api/ps").get("models") or []:
            size, vram = int(m.get("size") or 0), int(m.get("size_vram") or 0)
            rows.append({"name": m.get("name"), "size_bytes": size, "vram_bytes": vram, "gpu_percent": round(100.0 * vram / size, 1) if size else 0.0,
                         "expires_at": m.get("expires_at")})
        return rows

    def show(self, name: str) -> Dict[str, object]:
        d = self._json("POST", "/api/show", {"model": model_name(name)})
        return {k: d.get(k) for k in ("system", "parameters", "template", "license", "details", "capabilities", "modelfile")}

    def chat_stream(self, model: str, messages: List[Dict[str, object]], options: Optional[Dict[str, object]] = None,
                    timeout: float = 300.0) -> Iterator[Dict[str, object]]:
        payload = {"model": model_name(model), "messages": messages, "stream": True, "options": check_options(options)}
        return self._stream("POST", "/api/chat", payload, timeout)

    def chat(self, model: str, messages: List[Dict[str, object]], options: Optional[Dict[str, object]] = None, json_answer: bool = False,
             timeout: float = 120.0) -> str:
        payload = {"model": model_name(model), "messages": messages, "stream": False, "options": check_options(options)}
        if json_answer:
            payload["format"] = "json"
        text = str((self._json("POST", "/api/chat", payload, timeout).get("message") or {}).get("content", ""))
        # Reasoning models put their working in <think> tags; that is not part of the answer.
        return re.sub(r"<think>.*?</think>", "", text, flags=re.S).strip()

    def pull(self, name: str) -> Iterator[Dict[str, object]]:
        return self._stream("POST", "/api/pull", {"model": model_name(name), "stream": True}, 600.0)

    def delete(self, name: str) -> None:
        with self._open("DELETE", "/api/delete", {"model": model_name(name)}, 30.0) as resp:
            resp.read()

    def create(self, name: str, base: str, system: str = "", parameters: Optional[Dict[str, object]] = None,
               quantize: Optional[str] = None) -> Iterator[Dict[str, object]]:
        """
        Make a named variant of a model with its own instructions and parameters (the
        Modelfile fields FROM, SYSTEM and PARAMETER). The weights are not trained.
        `quantize` converts an unquantised (fp16/fp32) base model.
        """
        payload: Dict[str, object] = {"model": model_name(name), "from": model_name(base), "stream": True}
        if system:
            if len(system) > 20000:
                raise ValueError("the system prompt is longer than 20000 characters")
            payload["system"] = system
        if parameters:
            payload["parameters"] = check_options(parameters)
        if quantize:
            if quantize not in QUANT_LEVELS:
                raise ValueError(f"quantize must be one of {list(QUANT_LEVELS)}")
            payload["quantize"] = quantize
        return self._stream("POST", "/api/create", payload, 3600.0)


class Jobs:
    """Long Ollama operations (pull, create) in the background, with progress and cancellation."""

    def __init__(self, keep: int = 50, parallel: int = 3):
        self._jobs: Dict[str, Dict[str, object]] = {}
        self._cancel: Dict[str, threading.Event] = {}
        self._lock = threading.Lock()
        self._keep, self._parallel = keep, parallel

    def start(self, kind: str, model: str, steps: Iterator[Dict[str, object]]) -> Dict[str, object]:
        job_id = uuid.uuid4().hex[:12]
        job = {"id": job_id, "kind": kind, "model": model, "state": "running", "status": "starting", "percent": 0.0,
               "completed_bytes": 0, "total_bytes": 0, "error": None, "started_at": time.time(), "finished_at": None}
        with self._lock:
            running = [j for j in self._jobs.values() if j["state"] == "running"]
            if any(j["model"] == model and j["kind"] == kind for j in running):
                raise ValueError(f"a {kind} of {model} is already running")
            if len(running) >= self._parallel:
                raise ValueError("too many model jobs are running; wait for one to finish")
            for old in sorted((j for j in self._jobs.values() if j["state"] != "running"), key=lambda j: j["started_at"])[:max(0, len(self._jobs) - self._keep)]:
                self._jobs.pop(old["id"])
                self._cancel.pop(old["id"], None)
            self._jobs[job_id], self._cancel[job_id] = job, threading.Event()
        threading.Thread(target=self._run, args=(job_id, steps), daemon=True, name=f"ollama-{kind}").start()
        return dict(job)

    def _run(self, job_id: str, steps: Iterator[Dict[str, object]]) -> None:
        job, cancel, layers, last = self._jobs[job_id], self._cancel[job_id], {}, ""
        try:
            for step in steps:
                if cancel.is_set():
                    steps.close()  # closes the HTTP connection, which stops the download
                    self._finish(job, "cancelled")
                    return
                last = str(step.get("status", last))
                if step.get("digest") and step.get("total"):
                    layers[step["digest"]] = (int(step.get("completed") or 0), int(step["total"]))
                done, total = (sum(v[i] for v in layers.values()) for i in (0, 1))
                with self._lock:
                    job.update(status=last, completed_bytes=done, total_bytes=total, percent=round(100.0 * done / total, 1) if total else 0.0)
            if last == "success":
                job["percent"] = 100.0
                self._finish(job, "done")
            else:
                self._finish(job, "failed", "Ollama ended the operation without reporting success")
        except (OllamaError, ValueError) as e:
            self._finish(job, "failed", str(e))

    def _finish(self, job: Dict[str, object], state: str, error: Optional[str] = None) -> None:
        with self._lock:
            job.update(state=state, error=error, finished_at=time.time())

    def get(self, job_id: str) -> Dict[str, object]:
        with self._lock:
            if job_id not in self._jobs:
                raise LookupError("job not found")
            return dict(self._jobs[job_id])

    def all(self) -> List[Dict[str, object]]:
        with self._lock:
            return sorted((dict(j) for j in self._jobs.values()), key=lambda j: -j["started_at"])

    def cancel(self, job_id: str) -> Dict[str, object]:
        job = self.get(job_id)
        self._cancel[job_id].set()
        return job
