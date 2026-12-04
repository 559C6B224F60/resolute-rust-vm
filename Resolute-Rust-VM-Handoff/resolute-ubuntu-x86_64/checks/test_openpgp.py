"""Build ephemeral RSA OpenPGP v4 fixtures for an isolated APT test repository.

OpenSSL generates keys and signs messages. This module only encodes the test
key, certificate and cleartext signature packets, as specified in RFC 9580.
"""
from base64 import b64encode
from hashlib import sha1, sha512
import subprocess
import textwrap
import time

def n(value, size):
    return value.to_bytes(size, "big")

def mpi(value):
    return n(value.bit_length(), 2) + n(value, (value.bit_length()+7)//8)

def encoded_length(size):
    if size < 192:
        return bytes([size])
    if size < 8384:
        size -= 192
        return bytes([192 + (size >> 8), size & 255])
    return b"\xff" + n(size,4)

def packet(tag, body):
    return bytes([0xc0 | tag]) + encoded_length(len(body)) + body

def subpacket(tag, body):
    return encoded_length(len(body)+1) + bytes([tag]) + body

def armor(name, data):
    crc = 0xb704ce
    for byte in data:
        crc ^= byte << 16
        for _ in range(8):
            crc = (crc << 1) ^ (0x1864cfb if crc & 0x800000 else 0)
    encoded = "\n".join(textwrap.wrap(b64encode(data).decode(),64))
    check = b64encode(n(crc,3)).decode()
    return f"-----BEGIN PGP {name}-----\n\n{encoded}\n={check}\n-----END PGP {name}-----\n"

def sign_fixture(folder, text):
    folder.mkdir(mode=0o700)
    key=folder/"key.pem"
    subprocess.run(["openssl","genpkey","-quiet","-algorithm","RSA","-pkeyopt","rsa_keygen_bits:3072","-out",key],
                   check=True)
    mod=subprocess.check_output(["openssl","rsa","-in",key,"-noout","-modulus"]).partition(b"=")[2]
    when=n(int(time.time())-30,4)
    public=b"\x04"+when+b"\x01"+mpi(int(mod,16))+mpi(65537)
    framed=b"\x99"+n(len(public),2)+public
    fingerprint=sha1(framed).digest()
    hashed=subpacket(2,when)+subpacket(33,b"\x04"+fingerprint)
    unhashed=subpacket(16,fingerprint[-8:])

    def signature(kind, message, extra=b""):
        fields=hashed+extra
        head=bytes([4,kind,1,10])+n(len(fields),2)+fields
        material=message+head+b"\x04\xff"+n(len(head),4)
        raw=subprocess.check_output(["openssl","dgst","-sha512","-sign",key],input=material)
        check=sha512(material).digest()[:2]
        return packet(2, head+n(len(unhashed),2)+unhashed+check+mpi(int.from_bytes(raw,"big")))

    uid=b"Resolute local test <qa@example.invalid>"
    cert=signature(0x13,framed+b"\xb4"+n(len(uid),4)+uid,subpacket(27,b"\x03"))
    pubkey=armor("PUBLIC KEY BLOCK",packet(6,public)+packet(13,uid)+cert)
    canonical=b"\r\n".join(line.rstrip(b" \t") for line in text.splitlines())
    cleartext=b"\n".join((b"- "+line if line.startswith(b"-") else line) for line in text.splitlines())
    signed=(b"-----BEGIN PGP SIGNED MESSAGE-----\nHash: SHA512\n\n"+cleartext+b"\n"
            +armor("SIGNATURE",signature(0x01,canonical)).encode())
    return pubkey,signed
