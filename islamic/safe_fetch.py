#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Small HTTP client for addresses that the user configured (feeds, weather, prices, Home Assistant).

Only http/https. A host on a private, loopback or link-local address is refused
unless the user configured that exact host and port. Each redirect is checked
again, the connection goes to the address that was checked (no second DNS
lookup), and the size of the answer is limited.
"""

import http.client
import ipaddress
import json
import socket
import ssl
from typing import Dict, Iterable, Optional, Tuple
from urllib.parse import urljoin, urlsplit


class FetchError(Exception):
    """The address was refused or did not answer properly."""


def split_url(url: str) -> Tuple[str, str, int, str]:
    if not isinstance(url, str) or len(url) > 2048 or any(ord(c) < 33 for c in url):
        raise FetchError("invalid address")
    try:
        parts = urlsplit(url)
        port = parts.port or (443 if parts.scheme == "https" else 80)
    except ValueError as e:
        raise FetchError("invalid address") from e
    if parts.scheme not in ("http", "https") or not parts.hostname:
        raise FetchError("only http and https addresses are allowed")
    if parts.username or parts.password:
        raise FetchError("put credentials in the settings, not in the address")
    return parts.scheme, parts.hostname, port, (parts.path or "/") + (f"?{parts.query}" if parts.query else "")


def origin(url: str) -> Tuple[str, int]:
    _, host, port, _ = split_url(url)
    return host, port


def _resolve(host: str, port: int, allowed: bool) -> str:
    try:
        infos = socket.getaddrinfo(host, port, type=socket.SOCK_STREAM)
    except OSError as e:
        raise FetchError(f"cannot resolve {host}") from e
    addresses = [info[4][0].split("%")[0] for info in infos]
    for address in addresses:
        ip = ipaddress.ip_address(address)
        ip = getattr(ip, "ipv4_mapped", None) or ip
        if not allowed and (not ip.is_global or ip.is_multicast):
            raise FetchError(f"{host} is on a private network and was not configured by the user")
    return addresses[0]


class _Pinned(http.client.HTTPConnection):
    def __init__(self, address: str, host: str, port: int, tls: bool, timeout: float):
        super().__init__(host, port, timeout=timeout)
        self._address, self._tls = address, tls

    def connect(self) -> None:
        self.sock = socket.create_connection((self._address, self.port), self.timeout)
        if self._tls:
            context = ssl.create_default_context()
            context.minimum_version = ssl.TLSVersion.TLSv1_2
            self.sock = context.wrap_socket(self.sock, server_hostname=self.host)


def request(url: str, method: str = "GET", body: Optional[bytes] = None, headers: Optional[Dict[str, str]] = None,
            configured: Iterable[Tuple[str, int]] = (), timeout: float = 10.0, max_bytes: int = 2_000_000,
            redirects: int = 3) -> Tuple[int, Dict[str, str], bytes]:
    """`configured`: (host, port) pairs the user entered; only those may be on a private network."""
    trusted = set(configured)
    first = origin(url)
    headers = {"User-Agent": "HalalOS", **(headers or {})}
    while True:
        scheme, host, port, path = split_url(url)
        address = _resolve(host, port, (host, port) in trusted)
        conn = _Pinned(address, host, port, scheme == "https", timeout)
        try:
            conn.request(method, path, body=body, headers=headers)
            resp = conn.getresponse()
            location = resp.getheader("Location")
            if resp.status in (301, 302, 303, 307, 308) and location:
                if redirects <= 0 or method != "GET":
                    raise FetchError("too many redirects")
                redirects -= 1
                url = urljoin(url, location)
                if origin(url) != first:  # never hand a token to another host
                    headers = {k: v for k, v in headers.items() if k.lower() != "authorization"}
                continue
            data = resp.read(max_bytes + 1)
            if len(data) > max_bytes:
                raise FetchError(f"answer is larger than {max_bytes} bytes")
            return resp.status, {k.lower(): v for k, v in resp.getheaders()}, data
        except (OSError, http.client.HTTPException) as e:
            raise FetchError(f"{host} did not answer: {e}") from e
        finally:
            conn.close()


def get_json(url: str, **kwargs: object) -> object:
    status, _, data = request(url, **kwargs)
    if status != 200:
        raise FetchError(f"{origin(url)[0]} answered with status {status}")
    try:
        return json.loads(data.decode("utf-8"))
    except ValueError as e:
        raise FetchError("the answer is not JSON") from e


def pick(data: object, path: str) -> object:
    """Follow a dotted path such as 'rates.0.price' through decoded JSON."""
    for key in path.split("."):
        try:
            data = data[int(key)] if isinstance(data, list) else data[key]
        except (KeyError, IndexError, ValueError, TypeError) as e:
            raise FetchError(f"'{path}' is not in the answer") from e
    return data
