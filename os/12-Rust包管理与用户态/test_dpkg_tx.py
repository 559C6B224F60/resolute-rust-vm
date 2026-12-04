"""Test pure-Rust resolute-dpkg transactions: version cmp, unpack, configure, audit, remove, purge, traversal guard."""
import argparse
import os
from pathlib import Path
import subprocess
import tarfile
import io
import tempfile

HERE = Path(__file__).resolve().parent
BUNDLE = HERE.parent
ENV = {**os.environ, "LC_ALL": "C", "RESOLUTE_PURE_DPKG": "1", "RESOLUTE_STRICT_RUST": "1"}


def make_custom_deb(path: Path, control_text: bytes, entries):
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w") as tf:
        ti = tarfile.TarInfo("control")
        ti.size = len(control_text)
        tf.addfile(ti, io.BytesIO(control_text))
    ctrl_tar = buf.getvalue()

    dbuf = io.BytesIO()
    with tarfile.open(fileobj=dbuf, mode="w") as tf:
        for name, kind, payload, linkname in entries:
            ti = tarfile.TarInfo(name)
            ti.type = kind
            if kind == tarfile.SYMTYPE:
                ti.linkname = linkname
                ti.size = 0
                tf.addfile(ti)
            else:
                ti.size = len(payload)
                tf.addfile(ti, io.BytesIO(payload))
    data_tar = dbuf.getvalue()

    def ar_entry(name: str, payload: bytes) -> bytes:
        hdr = f"{name:<16}0           0     0     100644  {len(payload):<10}`\n".encode()
        out = hdr + payload
        if len(out) % 2:
            out += b"\n"
        return out

    with path.open("wb") as f:
        f.write(b"!<arch>\n")
        f.write(ar_entry("debian-binary", b"2.0\n"))
        f.write(ar_entry("control.tar", ctrl_tar))
        f.write(ar_entry("data.tar", data_tar))


def make_traversal_deb(path: Path):
    make_custom_deb(
        path,
        b"Package: evil\nVersion: 1.0\nArchitecture: amd64\nMaintainer: x\nDescription: x\n",
        [("../../etc/pwned", tarfile.REGTYPE, b"pwn", "")],
    )


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--dpkg", type=Path, required=True)
    args = parser.parse_args()
    dpkg = args.dpkg.resolve()
    hello_deb = BUNDLE / "05-验收输入/hello_2.10-5build1_amd64.deb"

    with tempfile.TemporaryDirectory(prefix="resolute-dpkg-tx-") as td:
        root = Path(td) / "root"
        admin = root / "var/lib/dpkg"
        (admin / "info").mkdir(parents=True)
        (admin / "status").write_text("")

        # 0. Dependency enforcement: missing libc6 should fail configure
        subprocess.run([dpkg, "--root", root, "--admindir", admin, "--unpack", hello_deb], check=True, env=ENV)
        dep_fail = subprocess.run([dpkg, "--root", root, "--admindir", admin, "--configure", "hello"], capture_output=True, text=True, env=ENV)
        assert dep_fail.returncode != 0 and "libc6" in dep_fail.stderr, dep_fail.stderr
        subprocess.run([dpkg, "--root", root, "--admindir", admin, "-P", "hello"], check=True, env=ENV)

        # Seed libc6 as installed (as in Ubuntu Base 26.04)
        (admin / "status").write_text("Package: libc6\nStatus: install ok installed\nArchitecture: amd64\nVersion: 2.43-2ubuntu2\nMaintainer: Ubuntu\nDescription: GNU C Library\n")

        # 1. Version ops & arch
        subprocess.run([dpkg, "--compare-versions", "2:4.1-1", "gt", "1:9.9"], check=True, env=ENV)
        arch = subprocess.check_output([dpkg, "--print-architecture"], env=ENV, text=True).strip()
        assert arch == "amd64", arch

        # 2. Unpack -> Audit -> Configure
        subprocess.run([dpkg, "--root", root, "--admindir", admin, "--unpack", hello_deb], check=True, env=ENV)
        audit1 = subprocess.check_output([dpkg, "--admindir", admin, "--audit"], env=ENV, text=True)
        assert "hello" in audit1 and "unpacked" in audit1, audit1
        assert (root / "usr/bin/hello").is_file()

        subprocess.run([dpkg, "--root", root, "--admindir", admin, "--configure", "hello"], check=True, env=ENV)
        audit2 = subprocess.check_output([dpkg, "--admindir", admin, "--audit"], env=ENV, text=True)
        assert audit2 == "", audit2

        # 3. Remove & Purge
        subprocess.run([dpkg, "--root", root, "--admindir", admin, "-P", "hello"], check=True, env=ENV)
        assert not (root / "usr/bin/hello").exists()
        assert "Package: hello" not in (admin / "status").read_text()

        # 4. Install (-i)
        subprocess.run([dpkg, "--root", root, "--admindir", admin, "-i", hello_deb], check=True, env=ENV)
        assert (root / "usr/bin/hello").is_file()
        assert "Status: install ok installed" in (admin / "status").read_text()

        # 5. Traversal, bad package name, and symlink escape rejection
        evil = Path(td) / "evil.deb"
        make_traversal_deb(evil)
        res = subprocess.run([dpkg, "--root", root, "--admindir", admin, "-i", evil], capture_output=True, text=True, env=ENV)
        assert res.returncode != 0 and "traversal" in res.stderr, res.stderr

        badpkg = Path(td) / "badpkg.deb"
        make_custom_deb(
            badpkg,
            b"Package: ../../etc/cron.d/pwn\nVersion: 1.0\nArchitecture: amd64\nMaintainer: x\nDescription: x\n",
            [("usr/share/doc/x", tarfile.REGTYPE, b"ok", "")],
        )
        res2 = subprocess.run([dpkg, "--root", root, "--admindir", admin, "-i", badpkg], capture_output=True, text=True, env=ENV)
        assert res2.returncode != 0 and "invalid Debian package name" in res2.stderr, res2.stderr

        sym_rel_esc = Path(td) / "sym_rel_esc.deb"
        make_custom_deb(
            sym_rel_esc,
            b"Package: symrel\nVersion: 1.0\nArchitecture: amd64\nMaintainer: x\nDescription: x\n",
            [("usr/local/esc", tarfile.SYMTYPE, b"", "../../../../etc/pwned")],
        )
        res3 = subprocess.run([dpkg, "--root", root, "--admindir", admin, "-i", sym_rel_esc], capture_output=True, text=True, env=ENV)
        assert res3.returncode != 0 and "escapes root" in res3.stderr, res3.stderr

        sym_abs = Path(td) / "sym_abs.deb"
        outside_dir = Path(td) / "outside_host_dir"
        outside_dir.mkdir()
        make_custom_deb(
            sym_abs,
            b"Package: symabs\nVersion: 1.0\nArchitecture: amd64\nMaintainer: x\nDescription: x\n",
            [
                ("usr/local/hostlink", tarfile.SYMTYPE, b"", str(outside_dir)),
                ("usr/local/hostlink/escaped", tarfile.REGTYPE, b"pwn", ""),
            ],
        )
        subprocess.run([dpkg, "--root", root, "--admindir", admin, "-i", sym_abs], check=True, env=ENV)
        assert not (outside_dir / "escaped").exists(), "symlink escaped --root to host!"

        print("PASS pure-Rust dpkg transactions: version, arch, unpack, audit, configure, purge, install, traversal-guard, symlink-confinement")


if __name__ == "__main__":
    main()
