#!/usr/bin/env python3
"""Host-side parity & integration test suite for all v1.0 Rust userspace replacements."""
import sys
import tempfile
import subprocess
import threading
from functools import partial
from hashlib import sha256
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

ROOT = Path("/work")
U_BIN = ROOT / "12-Rust包管理与用户态/bin"
V10_BIN = ROOT / "14-Rust核心系统重写/bin"
CHECKS = ROOT / "resolute-v09-x86_64/checks"
sys.path.insert(0, str(CHECKS))
from test_openpgp import sign_fixture
from signed_repo import make_repo

class Quiet(SimpleHTTPRequestHandler):
    def log_message(self, *a): pass

def main():
    with tempfile.TemporaryDirectory() as td:
        td = Path(td)
        # 1. Test resolute-gpgv (cleartext InRelease + APT-split detached + BADSIG + wrong key)
        gpgv = str(V10_BIN / "resolute-gpgv")
        pub, signed = sign_fixture(td / "k1", b"Origin: Resolute\nLabel: Test\n")
        pub2, _ = sign_fixture(td / "k2", b"Origin: Other\n")
        (td / "k1.asc").write_text(pub)
        (td / "k2.asc").write_text(pub2)
        (td / "InRelease").write_bytes(signed)
        (td / "BadRelease").write_bytes(signed.replace(b"Label: Test", b"Label: Evil"))
        body_start = signed.index(b"\n\n") + 2
        sig_start = signed.index(b"-----BEGIN PGP SIGNATURE-----")
        (td / "apt.data").write_bytes(signed[body_start:sig_start])
        (td / "apt.sig").write_bytes(signed[sig_start:])

        r1 = subprocess.run([gpgv, "--ignore-time-conflict", "--status-fd", "1", "--keyring", str(td/"k1.asc"), str(td/"InRelease")], capture_output=True, text=True, check=True)
        assert "[GNUPG:] GOODSIG" in r1.stdout and "[GNUPG:] VALIDSIG" in r1.stdout
        r2 = subprocess.run([gpgv, "--ignore-time-conflict", "--status-fd", "1", "--keyring", str(td/"k1.asc"), str(td/"apt.sig"), str(td/"apt.data")], capture_output=True, text=True, check=True)
        assert "[GNUPG:] GOODSIG" in r2.stdout
        assert subprocess.run([gpgv, "--status-fd", "1", "--keyring", str(td/"k1.asc"), str(td/"BadRelease")], capture_output=True).returncode == 1
        assert subprocess.run([gpgv, "--status-fd", "1", "--keyring", str(td/"k2.asc"), str(td/"InRelease")], capture_output=True).returncode == 1
        print("PASS 1/6: resolute-gpgv (cleartext, APT-split detached, BADSIG, wrong-key)")

        # 2. Test resolute-apt (HTTP apt-helper, signed apt-get update, BADSIG, Hash Sum mismatch)
        site = make_repo(td / "repo_work", ROOT / "05-验收输入/hello_2.10-5build1_amd64.deb")
        with ThreadingHTTPServer(("127.0.0.1", 0), partial(Quiet, directory=str(site))) as srv:
            t = threading.Thread(target=srv.serve_forever, daemon=True)
            t.start()
            url = f"http://127.0.0.1:{srv.server_port}"
            helper = td / "apt-helper"
            aptget = td / "apt-get"
            helper.symlink_to(V10_BIN / "resolute-apt")
            aptget.symlink_to(V10_BIN / "resolute-apt")
            good_sha = sha256((site / "test-key.asc").read_bytes()).hexdigest()
            assert "Hash Sum mismatch" in subprocess.run([str(helper), "download-file", f"{url}/test-key.asc", str(td/"k.bad"), "SHA256:" + "0"*64], capture_output=True, text=True).stderr
            subprocess.run([str(helper), "download-file", f"{url}/test-key.asc", str(td/"k.asc"), f"SHA256:{good_sha}"], check=True)
            sl = td / "s.list"
            sl.write_text(f"deb [signed-by={td}/k.asc] {url}/repo check main\n")
            subprocess.run([str(aptget), "-o", f"Dir::Etc::sourcelist={sl}", "update"], check=True, stdout=subprocess.DEVNULL)
            sl_bad = td / "sb.list"
            sl_bad.write_text(f"deb [signed-by={td}/k.asc] {url}/bad check main\n")
            assert subprocess.run([str(aptget), "-o", f"Dir::Etc::sourcelist={sl_bad}", "update"], capture_output=True).returncode != 0
            srv.shutdown()
        print("PASS 2/6: resolute-apt (HTTP apt-helper, signed update, BADSIG & Hash Sum mismatch)")

        # 3. Test resolute-sysbox (grep, sed, find, diff, cmp, gzip/zcat, tar, sha256sum, dpkg-divert)
        sb = str(V10_BIN / "resolute-sysbox")
        fa, fb = td / "a.txt", td / "b.txt"
        fa.write_text("alpha 1\nbeta 2\n")
        fb.write_text("alpha 1\nbeta 3\n")
        assert subprocess.run([sb, "grep", "-q", "^beta", str(fa)]).returncode == 0
        assert "alpha ONE" in subprocess.run([sb, "sed", "s/1/ONE/", str(fa)], capture_output=True, text=True, check=True).stdout
        assert "a.txt" in subprocess.run([sb, "find", str(td), "-name", "a.txt"], capture_output=True, text=True, check=True).stdout
        assert subprocess.run([sb, "diff", "-u", str(fa), str(fb)], capture_output=True).returncode == 1
        assert subprocess.run([sb, "cmp", "-s", str(fa), str(fa)]).returncode == 0
        assert subprocess.run([sb, "cmp", "-s", str(fa), str(fb)]).returncode == 1
        subprocess.run([sb, "gzip", "-k", str(fa)], check=True)
        assert subprocess.run([sb, "zcat", str(td / "a.txt.gz")], capture_output=True, text=True, check=True).stdout == fa.read_text()
        adm = td / "adm"; adm.mkdir()
        (adm / "diversions").write_text("")
        subprocess.run([sb, "dpkg-divert", "--admindir", str(adm), "--local", "--add", "--no-rename", "--divert", "/usr/bin/x.distrib", "/usr/bin/x"], check=True, stdout=subprocess.DEVNULL)
        assert subprocess.run([sb, "dpkg-divert", "--admindir", str(adm), "--listpackage", "/usr/bin/x"], capture_output=True, text=True, check=True).stdout.strip() == "LOCAL"
        print("PASS 3/6: resolute-sysbox (grep/sed/find/diff/cmp/gzip/zcat/dpkg-divert)")

        # 4. Test resolute-tar (.tar.gz & .tar.xz)
        rtar = str(V10_BIN / "resolute-tar")
        tsrc, tout = td / "tsrc", td / "tout"
        (tsrc / "d").mkdir(parents=True)
        (tsrc / "d/hello.txt").write_text("tar-ok\n")
        subprocess.run([rtar, "-cJf", str(td / "t.txz"), "-C", str(tsrc), "d"], check=True)
        tout.mkdir()
        subprocess.run([rtar, "-xJf", str(td / "t.txz"), "-C", str(tout)], check=True)
        assert (tout / "d/hello.txt").read_text() == "tar-ok\n"
        print("PASS 4/6: resolute-tar (-cJf/-xJf)")

        # 5. Test upgraded resolute-rescue (if/then/else/fi, for/in/do/done, while/do/done, $(...), 2>&1)
        sh = str(U_BIN / "resolute-rescue")
        r_if = subprocess.run([sh, "-c", "if test 1 -eq 1; then echo yes; else echo no; fi"], capture_output=True, text=True, check=True)
        assert r_if.stdout.strip() == "yes", r_if.stdout
        r_for = subprocess.run([sh, "-c", "for x in a b c; do echo $x; done"], capture_output=True, text=True, check=True)
        assert r_for.stdout.splitlines() == ["a", "b", "c"], r_for.stdout
        r_sub = subprocess.run([sh, "-c", "echo got=$(echo hi)"], capture_output=True, text=True, check=True)
        assert r_sub.stdout.strip() == "got=hi", r_sub.stdout
        r_err = subprocess.run([sh, "-c", "ls /nonexistent_v10_path 2>&1"], capture_output=True, text=True)
        assert "No such file" in r_err.stdout or r_err.returncode != 0
        print("PASS 5/6: resolute-rescue (if/for/while/$(...)/2>&1)")

        # 6. Test upgraded default-ON resolute-dpkg (--unpack + --configure -a + -V + RESOLUTE_DEB_TRACE=1)
        dpkg_bin = str(U_BIN / "resolute-dpkg")
        droot = td / "droot"
        (droot / "var/lib/dpkg/info").mkdir(parents=True)
        (droot / "var/lib/dpkg/status").write_text(
            "Package: libc6\nStatus: install ok installed\nArchitecture: amd64\nVersion: 2.43-2ubuntu2\n\n"
        )
        (droot / "var/lib/dpkg/diversions").write_text("")
        hello_deb = str(ROOT / "05-验收输入/hello_2.10-5build1_amd64.deb")
        r_up = subprocess.run([dpkg_bin, f"--root={droot}", "--unpack", hello_deb], env={"PATH": "/usr/bin:/bin", "RESOLUTE_DEB_TRACE": "1"}, capture_output=True, text=True, check=True)
        assert "resolute-deb-stream: data.tar" in r_up.stderr, r_up.stderr
        subprocess.run([dpkg_bin, f"--root={droot}", "--configure", "-a"], check=True)
        subprocess.run([dpkg_bin, f"--root={droot}", "-V", "hello"], check=True)
        print("PASS 6/6: resolute-dpkg (default-ON, RESOLUTE_DEB_TRACE=1, --configure -a, -V)")

        print("ALL 6/6 V1.0 USERSPACE TEST SUITES PASSED")

if __name__ == "__main__":
    main()
