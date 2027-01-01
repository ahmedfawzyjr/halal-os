"""Stands in for a FIDO2 key. Prints what `fido2-cred -M` and `fido2-assert -G`
print, signed with a P-256 key that openssl keeps in $SOFT_KEY."""
import base64
import hashlib
import os
import struct
import subprocess
import sys

KEY = os.environ["SOFT_KEY"]
# Bit 0 says that the user touched the key.
TOUCHED = int(os.environ.get("SOFT_TOUCH", "1"))


def openssl(*args, data=None):
    return subprocess.run(["openssl", *args], input=data, capture_output=True, check=True).stdout


def cbor_bytes(b):
    n = len(b)
    head = bytes([0x40 | n]) if n < 24 else bytes([0x58, n])
    return head + b


def text(b):
    return base64.b64encode(b).decode()


lines = sys.stdin.read().split("\n")
challenge, party = base64.b64decode(lines[0]), lines[1]
if os.environ.get("SOFT_REPLAY"):
    challenge = b"\0" * 32
party_hash = hashlib.sha256(party.encode()).digest()
if sys.argv[1] == "cred":
    if not os.path.exists(KEY):
        openssl("genpkey", "-algorithm", "EC", "-pkeyopt", "ec_paramgen_curve:P-256", "-out", KEY)
    point = openssl("pkey", "-in", KEY, "-pubout", "-outform", "DER")[-64:]
    key_id = hashlib.sha256(point).digest()
    cose = b"\xa5\x01\x02\x03\x26\x20\x01\x21" + cbor_bytes(point[:32]) + b"\x22" + cbor_bytes(point[32:])
    data = party_hash + bytes([0x40 | TOUCHED]) + struct.pack(">I", 1)
    data += bytes(16) + struct.pack(">H", 32) + key_id + cose
    middle = ["packed", text(cbor_bytes(data)), text(key_id)]
else:
    data = party_hash + bytes([TOUCHED]) + struct.pack(">I", 2)
    middle = [text(cbor_bytes(data))]
signature = openssl("dgst", "-sha256", "-sign", KEY, data=data + challenge)
print(text(challenge), party, *middle, text(signature), sep="\n")
