"""Compare Rust and the distribution dpkg-deb for both members of each package."""
from pathlib import Path
import hashlib
import subprocess
import sys
import tempfile

def digest(program, opt, path):
    with subprocess.Popen([program, opt, path], stdout=subprocess.PIPE) as p:
        result = hashlib.file_digest(p.stdout, "sha256").hexdigest()
        if p.wait() != 0:
            raise RuntimeError(f"{program} failed for {path}")
    return result

def compare(program, package):
    for opt in ("--ctrl-tarfile", "--fsys-tarfile"):
        expected = digest("dpkg-deb", opt, package)
        assert digest(program, opt, package) == expected, package
        print(package.name, opt, expected)

if __name__ == "__main__":
    binary, *packages = sys.argv[1:]
    with tempfile.TemporaryDirectory() as work:
        root = Path(work)
        (root/"src/DEBIAN").mkdir(parents=True)
        (root/"src/DEBIAN/control").write_text("Package: local-test\nVersion: 1\nArchitecture: all\nMaintainer: Test <test@example.invalid>\nDescription: Archive test\n")
        (root/"src/data").write_bytes(bytes(range(256)) * 768)
        for codec in ("none", "xz", "gzip", "zstd"):
            pkg = root/(codec+".deb")
            subprocess.run(["dpkg-deb", "--build", "--root-owner-group", "--uniform-compression", "-Z"+codec, root/"src", pkg], check=True, stdout=subprocess.DEVNULL)
            compare(binary, pkg)
        for name in packages:
            compare(binary, Path(name))
        bad = root/"incomplete.deb"
        bad.write_bytes(pkg.read_bytes()[:-20])
        for tool in ("dpkg-deb", binary):
            assert subprocess.run([tool,"--fsys-tarfile",bad], stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL).returncode != 0
        print("PASS: matching digests; both backends rejected the incomplete archive.")
