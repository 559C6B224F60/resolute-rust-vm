"""Make a small authenticated APT repository for the QEMU integration check."""
from email.utils import formatdate
from gzip import compress
from hashlib import sha256, sha512
from pathlib import Path
import subprocess

from test_openpgp import sign_fixture

SHA_HELLO = "b6e9bef3c865aa17757cd9ffa820c05a37833f8a6b58287afc9f32dedb345965"

def make_repo(folder, sample):
    data = sample.read_bytes()
    if sha256(data).hexdigest() != SHA_HELLO:
        raise ValueError("Expected the pinned Ubuntu Hello example package")
    web = folder/"served"
    distro = web/"repo/dists/check"
    index = distro/"main/binary-amd64"
    index.mkdir(parents=True)
    binary = "pool/hello_2.10-5build1_amd64.deb"
    (web/"repo/pool").mkdir()
    (web/"repo"/binary).write_bytes(data)
    metadata = subprocess.check_output(["dpkg-deb", "-f", sample]).rstrip(b"\n")
    # The package control record provides architecture, dependencies and version.
    # Keep the repository-layer path, length and checksums outside that record.
    content = metadata + f"\nFilename: {binary}\nSize: {len(data)}\nSHA256: {SHA_HELLO}\n\n".encode()
    index.joinpath("Packages").write_bytes(content)
    index.joinpath("Packages.gz").write_bytes(compress(content,mtime=0))
    release = (
        "Origin: Resolute QA\nLabel: Resolute Signed Test\nSuite: check\nCodename: check\n"
        f"Date: {formatdate(usegmt=True)}\nArchitectures: amd64\nComponents: main\n"
    )
    for name, digest in (("SHA256",sha256),("SHA512",sha512)):
        release += name+":\n"
        for program in ("Packages","Packages.gz"):
            item=index/program
            release += f" {digest(item.read_bytes()).hexdigest()} {item.stat().st_size} {item.relative_to(distro)}\n"
    (distro/"Release").write_text(release)
    pubkey, signed=sign_fixture(folder/"signing",release.encode())
    (web/"test-key.asc").write_text(pubkey)
    (distro/"InRelease").write_bytes(signed)
    bad=web/"bad/dists/check"
    bad.mkdir(parents=True)
    good=(distro/"InRelease").read_bytes()
    tampered=good.replace(b"Label: Resolute Signed Test",b"Label: Altered Signature Data")
    assert tampered != good
    (bad/"InRelease").write_bytes(tampered)
    altered = web/"bad-index/dists/check"
    (altered/"main/binary-amd64").mkdir(parents=True)
    (altered/"InRelease").write_bytes(good)
    for name in ("Packages","Packages.gz"):
        data=(index/name).read_bytes()
        damaged=bytes([data[0]^1])+data[1:]
        (altered/"main/binary-amd64"/name).write_bytes(damaged)
    return web
