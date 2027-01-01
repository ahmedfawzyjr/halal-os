#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
HMAC-SHA256 between the management server and one device. Each device has its
own random key, so one stolen device cannot speak for another.
"""

import hashlib
import hmac
import json
import time
from typing import Dict, Optional

MAX_SKEW = 300


class BadSignature(Exception):
    """A message was changed, is too old, or comes from someone else."""


def canonical(value: object) -> bytes:
    return json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode("utf-8")


def _mac(key: str, *parts: bytes) -> str:
    # Hash each part first, so that no two different lists of parts give the same bytes.
    return hmac.new(bytes.fromhex(key), b"".join(hashlib.sha256(p).digest() for p in parts), hashlib.sha256).hexdigest()


def request_signature(key: str, method: str, path: str, timestamp: str, nonce: str, body: bytes) -> str:
    return _mac(key, b"request", method.encode(), path.encode(), timestamp.encode(), nonce.encode(), body)


def response_signature(key: str, nonce: str, status: int, body: bytes) -> str:
    return _mac(key, b"response", nonce.encode(), str(status).encode(), body)


def sign_policy(key: str, device: str, serial: int, policy: Dict[str, object], issued_at: Optional[float] = None) -> Dict[str, object]:
    envelope = {"device": device, "serial": int(serial), "issued_at": int(issued_at if issued_at is not None else time.time()), "policy": policy}
    return {**envelope, "signature": _mac(key, b"policy", canonical(envelope))}


def open_policy(key: str, device: str, signed: Dict[str, object], last_serial: int = 0) -> Dict[str, object]:
    """Return the policy, or raise. An older serial than the one in force is a replay."""
    envelope = {k: signed.get(k) for k in ("device", "serial", "issued_at", "policy")}
    if not hmac.compare_digest(_mac(key, b"policy", canonical(envelope)), str(signed.get("signature", ""))):
        raise BadSignature("the policy signature is wrong")
    if envelope["device"] != device:
        raise BadSignature("the policy is for another device")
    if int(envelope["serial"]) < last_serial:
        raise BadSignature("the policy is older than the one in force")
    return dict(envelope["policy"])
