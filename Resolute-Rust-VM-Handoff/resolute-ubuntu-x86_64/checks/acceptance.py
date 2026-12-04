"""Destructive guest scenarios run on new qcow2 overlays. Requires Linux, QEMU and pexpect."""
import argparse
from contextlib import contextmanager
from functools import partial
from hashlib import sha256
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import os
from pathlib import Path
import shlex
import shutil
import signal
import subprocess
import tempfile
from threading import Thread
import time

import pexpect

BASE = Path(__file__).resolve().parents[1]
HELLO = "/var/cache/apt/archives/hello_2.10-5build1_amd64.deb"

def call(*args, **kw):
    return subprocess.run(args, check=True, **kw)

class Guest:
    def __init__(self, folder, profile, ram, firmware, network, recovery):
        env = os.environ.copy()
        emulator = shutil.which(env.get("QEMU_BIN", "qemu-system-x86_64"))
        if not emulator:
            raise RuntimeError("QEMU system emulator is missing")
        self.pid = folder/"pid"
        self.pid.unlink(missing_ok=True)
        env.update(QA_QEMU=emulator, QEMU_BIN=str(folder/"qa-qemu"), QA_PID=str(self.pid),
                   VM_BOOT=firmware, VM_NET=network, VM_ACCEL="tcg")
        env.pop("VM_RAM", None)
        if ram:
            env["VM_RAM"] = str(ram)
        self.prompt = "resolute-recovery# " if recovery else "resolute# "
        self.p = pexpect.spawn("sh", ["start-linux.sh"] + ([profile] if profile else []),
                               cwd=str(folder), env=env, encoding="utf-8", codec_errors="replace",
                               timeout=75, echo=False)
        try:
            self.p.expect_exact(self.prompt)
            self.startup = self.p.before
        except BaseException:
            self.p.close(force=True)
            raise

    def run(self, command, marker=None):
        self.p.sendline(command)
        try:
            self.p.expect_exact(self.prompt)
        except (pexpect.EOF, pexpect.TIMEOUT):
            print(self.p.before[-8000:],flush=True)
            raise
        lines = self.p.before.replace("\r", "").splitlines()
        if lines and lines[0].strip() == command.strip():
            lines.pop(0)
        output = "\n".join(lines)
        self.p.sendline('printf "__rc__%s\\n" "$?"')
        self.p.expect(r"(?m)^__rc__(\d+)\r*$")
        rc = int(self.p.match.group(1))
        self.p.expect_exact(self.prompt)
        if rc != 0 or (marker and marker not in output):
            raise RuntimeError(f"status {rc}, wanted {marker!r}\n{command}\n{output}")
        return output

    def stop(self, abrupt=False):
        if abrupt:
            pid = int(self.pid.read_text())
            if os.getsid(pid) != self.p.pid:
                raise RuntimeError("wrong emulator session")
            os.kill(pid, signal.SIGKILL)
        else:
            self.p.sendline("exit")
            self.p.expect_exact("Syncing virtual disk. Powering off.")
        self.p.expect(pexpect.EOF)
        self.p.close()
        if not abrupt and self.p.exitstatus != 0:
            raise RuntimeError(f"launcher returned {self.p.exitstatus}")

@contextmanager
def boot(folder, profile="", ram=None, firmware="direct", network="off", recovery=False):
    g = Guest(folder, profile, ram, firmware, network, recovery)
    try:
        yield g
        if g.p.isalive():
            g.stop()
    finally:
        if g.p.isalive():
            g.p.close(force=True)

class QuietHTTP(SimpleHTTPRequestHandler):
    def log_message(self, *args):
        pass

@contextmanager
def http(directory):
    with ThreadingHTTPServer(("127.0.0.1", 0), partial(QuietHTTP, directory=str(directory))) as server:
        t = Thread(target=server.serve_forever, daemon=True)
        t.start()
        try:
            yield f"http://10.0.2.2:{server.server_port}"
        finally:
            server.shutdown()
            t.join()

def recovery(folder):
    with boot(folder,"low") as g:
        g.run("mv /usr/local/bin/yash3 /root/qa-yash && sync")
    with boot(folder,"low",recovery=True) as g:
        g.run('echo "$SHELL"', "/bin/dash")
        g.run("mv /root/qa-yash /usr/local/bin/yash3 && sync")
    with boot(folder,"low") as g:
        g.run("readlink /proc/$$/exe","/usr/local/bin/yash3")
    print("48 MiB: missing primary shell, recovery console, then restored Rust login.")

def interruption(folder):
    with boot(folder) as g:
        g.run(f"RESOLUTE_DEB_TRACE=1 dpkg --unpack {HELLO}", "resolute-deb-stream: data.tar")
        g.run("dpkg-query -W -f='${Status}\\n' hello","install ok unpacked")
        g.run("printf 'retained\\n' > /root/proof && sync")
        g.stop(abrupt=True)
    with boot(folder) as g:
        digest=sha256(b"retained\n").hexdigest()
        g.run(f"printf '%s  /root/proof\\n' {digest} | sha256sum -c -", "/root/proof: OK")
        g.run("dpkg --audit","hello")
        g.run("dpkg --configure -a && hello","Hello, world!")
        g.run('test -z "$(dpkg --audit)"')
    print("96 MiB: synced data survived forced termination; pending dpkg package configured, audit empty.")

def storage(folder):
    vol = folder/"scratch.raw"
    with vol.open("wb") as f:
        f.truncate(4*1024*1024)
    call("mke2fs","-q","-F","-t","ext2","-b","4096","-m","0","-O","none,filetype,sparse_super,large_file",vol)
    with boot(folder) as g:
        g.run("mkdir -p /mnt/qa && mount -t ext2 /dev/vdb /mnt/qa && echo keep > /mnt/qa/before && sync")
        g.run("if dd if=/dev/zero of=/mnt/qa/fill bs=4096 count=1536 2>/tmp/err; then false; else grep -i 'No space left on device' /tmp/err; fi", "No space left on device")
        g.run('rm /mnt/qa/fill && echo next > /mnt/qa/after && sync && test "$(cat /mnt/qa/before)" = keep && test "$(cat /mnt/qa/after)" = next && umount /mnt/qa')
    call("e2fsck","-fn",vol,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
    print("Scratch ext2 full: existing data retained, writes resumed, offline e2fsck clean.")

def low_install(folder):
    with boot(folder,ram=64) as g:
        g.run(f"RESOLUTE_DEB_TRACE=1 apt-get -y install {HELLO}", "resolute-deb-stream: data.tar")
        g.run("hello","Hello, world!")
    with boot(folder,ram=64) as g:
        g.run("hello","Hello, world!")
    print("64 MiB: APT installed official Hello through Rust, then Hello ran after reboot.")

def fast(folder):
    digest=sha256(bytes(2*1024*1024)).hexdigest()
    with boot(folder,"fast") as g:
        g.run('test "$(nproc)" = 2 && test "$(getconf _NPROCESSORS_ONLN)" = 2')
        g.run("head -c 2097152 /dev/zero | sha256sum > /tmp/a & a=$!; head -c 2097152 /dev/zero | sha256sum > /tmp/b & b=$!; "
              f'wait "$a" && wait "$b" && grep -q "^{digest} " /tmp/a && cmp /tmp/a /tmp/b')
    print("Fast: two visible CPUs; concurrent workers matched the known digest.")

def boundaries(folder):
    (folder/"payload").write_bytes(b"integrity\n")
    digest=sha256(b"integrity\n").hexdigest()
    with http(folder) as url, boot(folder,network="nat",firmware="uefi") as g:
        g.run("printf 'private\\n' > /tmp/private && chmod 600 /tmp/private && setpriv --reuid=65534 --regid=65534 --clear-groups id -u","65534")
        g.run("if setpriv --reuid=65534 --regid=65534 --clear-groups cat /tmp/private 2>/tmp/err; then false; else grep -i 'Permission denied' /tmp/err; fi","Permission denied")
        fetch=f"/usr/lib/apt/apt-helper -o Acquire::Retries=0 download-file {url}/payload"
        g.run(f"if {fetch} /tmp/bad SHA256:{'0'*64} >/tmp/result 2>&1; then false; else grep -i 'Hash Sum mismatch' /tmp/result; fi","Hash Sum mismatch")
        g.run(f"{fetch} /tmp/good SHA256:{digest} >/dev/null && sha256sum /tmp/good",digest)
        g.run(f"dpkg-deb -f {HELLO} Package","hello")
        g.run(f"head -c 160 {HELLO} >/tmp/incomplete.deb; if dpkg-deb --fsys-tarfile /tmp/incomplete.deb >/dev/null; then false; else echo rejected; fi","rejected")
    print("UEFI: UID 65534 denied on mode 0600; APT rejected wrong hash, accepted the correct hash; truncated archive rejected.")

def reinstall(folder):
    pkg = Path(options.dpkg).resolve()
    manifest = (BASE / "checks/archive-inputs.txt").read_text().splitlines()
    expected = next(line.split()[3] for line in manifest if line.startswith("dpkg "))
    if sha256(pkg.read_bytes()).hexdigest() != expected:
        raise ValueError("Expected stock Ubuntu dpkg 1.23.7ubuntu1 amd64")
    with http(pkg.parent) as url, boot(folder,network="nat") as g:
        g.run(f"/usr/lib/apt/apt-helper download-file {url}/{pkg.name} /var/cache/apt/archives/dpkg-test.deb SHA256:{expected}")
        g.run("sha256sum /usr/bin/dpkg /usr/bin/dpkg-deb >/root/dispatch.sha")
        log=g.run("RESOLUTE_DEB_TRACE=1 dpkg -i /var/cache/apt/archives/dpkg-test.deb","Setting up dpkg")
        if "resolute-deb-stream: data.tar" not in log:
            raise AssertionError("dpkg did not use the Rust decoder")
        print(next(line for line in log.splitlines() if "resolute-deb-stream:" in line))
        g.run("sha256sum -c /root/dispatch.sha","/usr/bin/dpkg-deb: OK")
        g.run('test "$(dpkg-divert --listpackage /usr/bin/dpkg-deb)" = LOCAL && dpkg-deb --resolute-version',"resolute-deb-stream")
        g.run(f"apt-get -y install {HELLO} && hello","Hello, world!")
        g.run('test -z "$(dpkg --audit)"')
    print("Stock dpkg reinstalled and configured. Dispatcher preserved; subsequent APT installation passed.")

def minimal(folder):
    with boot(folder,ram=32,firmware="auto") as g:
        print(g.run("vm-status","MemAvailable:"))
        g.run("printf tiny | wc -c","4")
        g.run("printf 'persistent\\n' >/root/tiny-note")
    with boot(folder,ram=32,firmware="auto") as g:
        g.run("cat /root/tiny-note","persistent")
    print("32 MiB: shell, pipeline and file persistence after clean shutdown.")

def supervision(folder):
    with boot(folder,"low") as g:
        g.run("sh -c 'sleep 1 & echo $! > /tmp/orphan'; sleep 2; test ! -d /proc/$(cat /tmp/orphan)")
        g.p.sendline("kill -KILL $$")
        g.prompt = "resolute-recovery# "
        g.p.expect_exact(g.prompt)
        g.run('echo "$SHELL"', "/bin/dash")
        g.p.sendline("exit 127")
        g.p.expect_exact("Syncing virtual disk. Powering off.")
        g.p.expect(pexpect.EOF)
        g.p.close()
        if g.p.exitstatus != 0:
            raise RuntimeError("unclean shutdown")
    print("48 MiB: orphan reaped, signal triggered recovery, deliberate exit 127 shut down cleanly.")

def kernel_abi(folder):
    lib = BASE/"kernel/vdso/vdso_x86_64.so"
    probe = folder/"vdso-probe"
    call("rustc","--edition","2021","-C","opt-level=s","-C","strip=symbols",
         BASE/"checks/vdso-probe.rs","-o",probe,env=dict(os.environ,VDSO_ELF=str(lib)))
    digest = sha256(probe.read_bytes()).hexdigest()
    for profile in ("low","fast"):
        with http(folder) as url, boot(folder,profile,network="nat") as g:
            g.run(f"/usr/lib/apt/apt-helper download-file {url}/vdso-probe /tmp/probe SHA256:{digest} && chmod 755 /tmp/probe")
            print(profile,g.run("/tmp/probe","VDSO-PASS"))
            g.run("vm-status","MemAvailable:")
            g.run('if /usr/local/sbin/vm-init; then false; else test "$?" = 2; fi')
            g.run("rm /tmp/probe")

def package_runtime(folder):
    probe=folder/"debconf-probe"
    call("rustc","--edition","2021","-C","opt-level=s","-C","strip=symbols",
         BASE/"checks/debconf-probe.rs","-o",probe)
    digest=sha256(probe.read_bytes()).hexdigest()
    with http(folder) as url,boot(folder,ram=64,network="nat") as g:
        g.run(f"/usr/lib/apt/apt-helper download-file {url}/debconf-probe /tmp/probe SHA256:{digest} && chmod 755 /tmp/probe")
        g.run("dpkg-query -W libdebconfclient0","0.280ubuntu1+resolute1")
        g.run("printf '0 accepted\\n30  back\\n0\\n10 no template\\n0 bye\\n' | DEBCONF_REDIR=1 /tmp/probe libdebconfclient.so.0 3>/tmp/requests","reply 4 code 0")
        g.run("grep -x 'SUBST pkg/q 42 0.50' /tmp/requests && grep -x 'STOP' /tmp/requests","STOP")
        g.run("LD_DEBUG=libs /usr/sbin/update-passwd --help 2>/tmp/loader >/dev/null; grep 'calling init:.*libdebconfclient.so.0' /tmp/loader","libdebconfclient.so.0")
        g.run("mv /usr/lib/resolute/dpkg-deb.distrib /tmp/native-deb")
        g.run(f"dpkg-deb --field {HELLO} Package Version","Version: 2.10-5build1")
        g.run("mv /tmp/native-deb /usr/lib/resolute/dpkg-deb.distrib")
        g.run("mv /usr/lib/resolute/dpkg.distrib /tmp/native")
        g.run("dpkg --compare-versions 1:1.0~rc2-1 lt 1:1.0-1 && dpkg --validate-version 0.280ubuntu1+resolute1")
        g.run("mv /tmp/native /usr/lib/resolute/dpkg.distrib")
        g.run("dpkg --validate-version 'xx' >/dev/null 2>&1; test \"$?\" = 1")
        g.run("test -z \"$(dpkg -V libdebconfclient0 resolute-dpkg-version)\"")
    print("64 MiB: packaged Rust DSO loaded by Ubuntu update-passwd; protocol and formatted callbacks passed; Rust version operations independent of native dpkg.")

def remove_reinstall(folder):
    package=BASE/"userspace/packages/resolute-dpkg-version_0.5_amd64.deb"
    with http(package.parent) as url,boot(folder,network="nat") as g:
        g.run(f"/usr/lib/apt/apt-helper download-file {url}/{package.name} /tmp/version.deb SHA256:{sha256(package.read_bytes()).hexdigest()}")
        g.run("sha256sum /usr/bin/dpkg >/tmp/wrapper && cp /usr/lib/resolute/dpkg.distrib /tmp/orig")
        g.run("dpkg -r resolute-dpkg-version && cmp /usr/bin/dpkg /tmp/orig && dpkg --version","Debian")
        g.run("dpkg -i /tmp/version.deb && sha256sum -c /tmp/wrapper","/usr/bin/dpkg: OK")
        g.run('test "$(dpkg-divert --listpackage /usr/bin/dpkg)" = resolute-dpkg-version && test -z "$(dpkg --audit)"')
    print("Local package removal restored original dpkg byte-for-byte; reinstall restored Rust binary and diversion.")

def rust_uefi(folder):
    for ram in (64,96,256):
        with boot(folder,"fast" if ram==256 else "",ram=ram,firmware="auto") as g:
            assert "Resolute Rust UEFI: entering kernel" in g.startup, g.startup
            g.run("vm-status","Ubuntu 26.04 LTS")
            if ram==256:
                g.run('test "$(nproc)" = 2')
            elif ram==96:
                g.run(f"apt-get -y install {HELLO} && hello","Hello, world!")
            if ram==64:
                g.run("echo retained >/root/uefi-note")
            if ram==96:
                g.run("cat /root/uefi-note","retained")
        print(f"PASS UEFI handoff at {ram} MiB",flush=True)
    print("Rust UEFI: tested command line, persistence, package installation and 2 vCPUs.")

def signed_apt(folder):
    from signed_repo import make_repo
    site=make_repo(folder,Path(options.hello_deb).resolve())
    digest=sha256((site/"test-key.asc").read_bytes()).hexdigest()
    with http(site) as url,boot(folder,ram=96,firmware="auto",network="nat") as g:
        g.run("dpkg-query -W libxxhash0","0.8.3-2build1+resolute1")
        g.run('test -z "$(dpkg -V libxxhash0)"')
        g.run(f"/usr/lib/apt/apt-helper download-file {url}/test-key.asc /tmp/test-key.asc SHA256:{digest}")
        g.run("chmod 0644 /tmp/test-key.asc")
        conf="-o Dir::Etc::sourcelist=/tmp/qa.list -o Dir::Etc::sourceparts=- -o Acquire::Languages=none"
        def source(path):
            g.run(f"printf '%s\\n' 'deb [signed-by=/tmp/test-key.asc] {url}/{path} check main' > /tmp/qa.list")
        source("repo")
        g.run("apt-get --version", "resolute-apt")
        g.run(f"apt-get {conf} -o APT::Update::Error-Mode=any update", "GOODSIG")
        g.run(f"apt-cache {conf} policy hello", "2.10-5build1")
        # Force a repository fetch instead of using the provisioned local sample.
        g.run(f"rm -f {HELLO}")
        g.run(f"apt-get {conf} -s install hello", "Inst hello (2.10-5build1)")
        g.run(f"test ! -e {HELLO}")
        g.run('test "$RESOLUTE_SMALL_VM" = 1')
        g.run(f"apt-get {conf} -y install hello && hello","Hello, world!")
        hello_sha = sha256(Path(options.hello_deb).resolve().read_bytes()).hexdigest()
        g.run(f"printf '%s  %s\\n' {hello_sha} {HELLO} | sha256sum -c -", "amd64.deb: OK")
        g.run("apt-get -y remove hello && test ! -e /usr/bin/hello", "Removing hello")
        g.run('test -z "$(dpkg --audit)"')
        source("bad")
        g.run(f"if apt-get {conf} -o APT::Update::Error-Mode=any update >/tmp/rejected 2>&1; then false; else grep -Ei 'BADSIG|invalid signature|signatures were invalid|not signed' /tmp/rejected; fi")
        source("bad-index")
        g.run(f"if apt-get {conf} -o APT::Update::Error-Mode=any update >/tmp/rejected 2>&1; then false; else grep -F 'Hash Sum mismatch' /tmp/rejected; fi")
    print("Signed local repository: Rust APT verified the signature and package hash, installed and removed Hello, and rejected the modified signature and index.")

CASES={"signed_apt":signed_apt,"rust_uefi":rust_uefi,"package_runtime":package_runtime,"remove_reinstall":remove_reinstall,"minimal":minimal,"supervision":supervision,"kernel_abi":kernel_abi,"recovery":recovery,"interruption":interruption,"storage":storage,"low_install":low_install,"fast":fast,"boundaries":boundaries,"reinstall":reinstall}
if __name__ == "__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("case",nargs="?",choices=["all",*CASES],default="all")
    parser.add_argument("--dpkg",help="stock Ubuntu dpkg_1.23.7ubuntu1_amd64.deb (required for reinstall)")
    parser.add_argument("--hello-deb",help="pinned Ubuntu Hello amd64 .deb for the signed_apt check")
    options=parser.parse_args()
    for name, test in CASES.items():
        if options.case not in ("all",name):
            continue
        if name=="reinstall" and not options.dpkg:
            if options.case=="reinstall": parser.error("reinstall requires --dpkg")
            print("SKIP reinstall: supply --dpkg to include the official package")
            continue
        if name=="signed_apt" and not options.hello_deb:
            if options.case=="signed_apt": parser.error("signed_apt requires --hello-deb")
            print("SKIP signed_apt: supply --hello-deb to check the local signed repository")
            continue
        with tempfile.TemporaryDirectory(prefix="resolute-qa-") as directory:
            folder=Path(directory)
            for item in ("start-linux.sh","resolute-kernel","firmware"):
                (folder/item).symlink_to(BASE/item)
            image=folder/"resolute-rust.qcow2"
            call("qemu-img","create","-q","-f","qcow2","-F","qcow2","-b",BASE/image.name,image)
            wrapper=folder/"qa-qemu"
            wrapper.write_text('''#!/bin/sh
if [ -f scratch.raw ]; then
  set -- "$@" -drive if=none,id=extra,format=raw,file=scratch.raw -device virtio-blk-pci,drive=extra,disable-legacy=on,queue-size=64,num-queues=1,discard=off,write-zeroes=off,event_idx=off,indirect_desc=off,queue_reset=off
fi
exec "$QA_QEMU" -pidfile "$QA_PID" "$@"
''')
            wrapper.chmod(0o755)
            start=time.monotonic()
            test(folder)
            call("qemu-img","check","-q",image)
            print(f"PASS {name} ({time.monotonic()-start:.1f}s); qcow2 overlay clean")
