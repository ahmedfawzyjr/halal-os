#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Exam mode on the device: a local web proxy that only connects to the exam's
domains, and a log of refused addresses.

The proxy stops what goes through it. To keep programs from going around it,
the device must also block other outgoing connections; firewall_rules() gives
nftables rules for that, which need root to load.
"""

import re
import select
import socket
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from typing import Dict, List, Optional
from urllib.parse import urlsplit

from policy_engine import check_exam_url


def check_domain(value: object) -> str:
    domain = str(value).strip().lower().rstrip(".")
    if len(domain) > 253 or not re.fullmatch(r"([a-z0-9]([a-z0-9\-]{0,61}[a-z0-9])?\.)+[a-z][a-z0-9\-]{0,61}[a-z0-9]", domain):
        raise ValueError(f"invalid domain: {value}")
    return domain


def firewall_rules(proxy_user: str) -> str:
    """Only the account that runs the proxy may open connections to other machines. Name lookups stay open."""
    if not re.fullmatch(r"[a-z_][a-z0-9_\-]{0,31}", proxy_user):
        raise ValueError("invalid user name")
    return ("table inet halal_exam {\n  chain output {\n    type filter hook output priority 0; policy drop;\n"
            f"    oifname \"lo\" accept\n    meta l4proto {{ tcp, udp }} th dport 53 accept\n    meta skuid \"{proxy_user}\" accept\n    meta skuid \"root\" accept\n  }}\n}}\n")


class ExamSession:
    def __init__(self, title: str, domains: List[str], ends_at: float, port: int = 0, connect=socket.create_connection):
        self.title, self.domains, self.ends_at = title, [check_domain(d) for d in domains], float(ends_at)
        self.blocked: List[Dict[str, object]] = []
        self._connect = connect
        self._policy = {"exam_lock": {"enabled": True, "allowed_domains": self.domains}}
        session = self

        class Proxy(BaseHTTPRequestHandler):
            timeout = 60

            def _open(self, host: str, port: int) -> Optional[socket.socket]:
                allowed = not session.active or check_exam_url(session._policy, f"https://{host}/")["allowed"]
                if not allowed or port not in (80, 443):
                    session._note(host)
                    self.send_error(403, "Blocked during the exam")
                    return None
                try:
                    return session._connect((host, port), 15)
                except OSError:
                    self.send_error(502, "The site did not answer")
                    return None

            def do_CONNECT(self) -> None:
                host, _, port = self.path.rpartition(":")
                upstream = self._open(host.strip("[]"), int(port) if port.isdigit() else 0)
                if upstream is None:
                    return
                with upstream:
                    self.send_response(200, "Connection established")
                    self.end_headers()
                    self._relay(upstream)
                self.close_connection = True

            def _plain(self) -> None:
                try:
                    url = urlsplit(self.path)
                    host, port = url.hostname, url.port or 80
                except ValueError:
                    host = None
                length = self.headers.get("Content-Length", "0")
                if not host or url.scheme != "http" or not length.isdigit() or int(length) > 50_000_000 or self.headers.get("Transfer-Encoding"):
                    self.send_error(400, "Bad request")
                    return
                upstream = self._open(host, port)
                if upstream is None:
                    return
                with upstream:
                    # Host comes from the checked address, so it cannot name another site on the same server.
                    head = [f"{self.command} {url.path or '/'}{'?' + url.query if url.query else ''} HTTP/1.1", f"Host: {url.netloc.rpartition('@')[2]}", "Connection: close"]
                    head += [f"{k}: {v}" for k, v in self.headers.items() if k.lower() not in ("host", "connection", "proxy-connection", "proxy-authorization")]
                    upstream.sendall(("\r\n".join(head) + "\r\n\r\n").encode("latin-1") + self.rfile.read(int(length)))
                    while True:
                        data = upstream.recv(65536)
                        if not data:
                            break
                        self.wfile.write(data)
                self.close_connection = True

            do_GET = do_POST = do_HEAD = do_PUT = do_DELETE = do_PATCH = do_OPTIONS = _plain

            def _relay(self, upstream: socket.socket) -> None:
                pair = [self.connection, upstream]
                while True:
                    ready, _, _ = select.select(pair, [], [], 60)
                    if not ready:
                        return
                    for side in ready:
                        data = side.recv(65536)
                        if not data:
                            return
                        (upstream if side is self.connection else self.connection).sendall(data)

            def log_message(self, *args: object) -> None:
                pass

        self._server = ThreadingHTTPServer(("127.0.0.1", port), Proxy)
        self._server.daemon_threads = True
        self.port = self._server.server_address[1]
        threading.Thread(target=self._server.serve_forever, daemon=True, name="exam-proxy").start()

    @property
    def active(self) -> bool:
        return time.time() < self.ends_at

    def _note(self, host: str) -> None:
        if len(self.blocked) < 1000:
            self.blocked.append({"at": int(time.time()), "host": host[:253]})

    def status(self) -> Dict[str, object]:
        return {"title": self.title, "active": self.active, "ends_at": int(self.ends_at), "remaining_seconds": max(0, int(self.ends_at - time.time())),
                "allowed_domains": self.domains, "proxy": f"http://127.0.0.1:{self.port}", "blocked_attempts": len(self.blocked)}

    def stop(self) -> None:
        self._server.shutdown()
        self._server.server_close()
