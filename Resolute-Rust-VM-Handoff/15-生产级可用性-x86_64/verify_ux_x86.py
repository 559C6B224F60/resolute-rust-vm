#!/usr/bin/env python3
"""Exercise the x86-64 production features with clean qcow2 overlays and PTYs."""

import argparse
from email.utils import formatdate
from gzip import compress
from contextlib import contextmanager
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import hashlib
import os
from pathlib import Path
import re
import shlex
import ssl
from socketserver import BaseRequestHandler, UDPServer
import struct
import subprocess
import sys
import tempfile
import threading

import pexpect

UX = Path(__file__).resolve().parent
ROOT = UX.parent.parent
PROMPT = 'resolute# '
PROXIES = 'http_proxy https_proxy HTTP_PROXY HTTPS_PROXY all_proxy ALL_PROXY'.split()
DISK = {'ubuntu': 'resolute-rust.qcow2', 'pure-rust': 'resolute-pure-rust.qcow2'}
HOST_QEMU = os.environ.get('QEMU_SYSTEM_X86_64', 'qemu-system-x86_64')


def environment(dist, **values):
    env = {key: value for key, value in os.environ.items()
           if key not in PROXIES and not key.startswith('VM_')}
    env.update(RESOLUTE_DIST=str(dist), QEMU_SYSTEM_X86_64=HOST_QEMU)
    env.update({key: str(value) for key, value in values.items()})
    return env


def launcher(mode):
    return ['sh', str(ROOT / f'start-macos-x86-{mode}.sh')]


def invoke(*args, **kwargs):
    return subprocess.run(args, check=True, **kwargs)


@contextmanager
def session(mode, dist, log, **values):
    with log.open('w') as stream:
        with pexpect.spawn(*split(launcher(mode)), env=environment(dist, **values), encoding='utf-8',
                           codec_errors='replace', echo=False, timeout=360) as guest:
            guest.logfile_read = stream
            try:
                guest.expect_exact(PROMPT)
                yield guest
            except pexpect.EOF as error:
                guest.close()
                stream.write(f"\nlauncher status {guest.exitstatus}, signal {guest.signalstatus}\n")
                raise RuntimeError(f"launcher exited {guest.exitstatus}, signal {guest.signalstatus}") from error


def split(argv):
    return argv[0], argv[1:]


def command(guest, statement, expect=None, status=0):
    guest.sendline(statement)
    guest.expect_exact(PROMPT)
    output = guest.before.replace('\r', '')
    guest.sendline('echo __RESOLUTE_UX_RC__$?')
    guest.expect(r'(?m)^__RESOLUTE_UX_RC__(\d+)\r*$')
    actual = int(guest.match[1])
    guest.expect_exact(PROMPT)
    if actual != status or (expect is not None and not re.search(expect, output, re.M)):
        raise RuntimeError(f'{statement!r} returned {actual}\n{output[-3000:]}')
    return output


def stop(guest, program='exit'):
    guest.sendline(program)
    guest.expect_exact('Syncing virtual disk. Powering off.')
    guest.expect(pexpect.EOF)
    guest.close()
    if guest.exitstatus != 0:
        raise RuntimeError(f'QEMU shutdown failed: {guest.exitstatus}, {guest.signalstatus}')


def isolated(mode, dist, temporary):
    source = dist / DISK[mode]
    test = temporary / f'resolute-{mode}-x86_64'
    test.mkdir()
    for item in ('resolute-kernel', 'bios.bin', 'firmware'):
        (test / item).symlink_to((dist / item).resolve())
    invoke('qemu-img', 'create', '-q', '-f', 'qcow2', '-F', 'qcow2', '-b', source.resolve(), test / source.name)
    return test


def fsck_image(image, directory):
    from overlay_ubuntu import extents
    with tempfile.TemporaryDirectory(prefix='resolute-fsck-') as name:
        work = Path(name)
        raw = work / 'disk.raw'
        part = work / 'root.ext2'
        invoke('qemu-img', 'convert', '-f', 'qcow2', '-O', 'raw', image, raw)
        _, (offset, count) = extents(raw)
        invoke('dd', f'if={raw}', f'of={part}', 'bs=4M', f'skip={offset}', f'count={count}',
               'iflag=skip_bytes,count_bytes', 'conv=sparse', 'status=none')
        with (directory / 'e2fsck-root.log').open('w') as log:
            invoke('e2fsck', '-fn', part, stdout=log, stderr=subprocess.STDOUT)


def with_memory(mode, dist, evidence, ram):
    with tempfile.TemporaryDirectory(prefix='resolute-memory-') as name:
        disk = isolated(mode, dist, Path(name))
        for index in (1, 2):
            with session(mode, disk, evidence / f'boot{index}.log', VM_NET='off', VM_RAM=ram) as guest:
                command(guest, 'date +%Y', r'^(202[6-9]|20[3-9][0-9]|2[1-9][0-9]{2}|[3-9][0-9]{3})$')
                if index == 1:
                    command(guest, 'echo ux-persist | tr a-z A-Z > /root/ux-persist')
                    if mode == 'ubuntu' and ram == 32:
                        command(guest, 'echo ux-yash-history', r'^ux-yash-history$')
                command(guest, 'cat /root/ux-persist', r'^UX-PERSIST$')
                if index == 2 and mode == 'ubuntu' and ram == 32:
                    command(guest, 'cat /root/.sh_history', r'^echo ux-yash-history$')
                stop(guest)
        fsck_image(disk / DISK[mode], evidence)


def run_bridge(mode, dist, evidence):
    with tempfile.TemporaryDirectory(prefix='resolute-bridge-') as name:
        work = Path(name)
        disk = isolated(mode, dist, work)
        share = work / 'share'
        incoming = share / 'incoming'
        incoming.mkdir(parents=True)
        sample = incoming / 'test executable'
        data = hashlib.shake_256(b'resolute-v3-bridge-test').digest(2 * 1024 * 1024 + 117)
        sample.write_bytes(data)
        sample.chmod(0o755)
        (incoming / 'empty').mkdir()
        hash_value = hashlib.sha256(data).hexdigest()
        options = environment(disk, VM_SHARE=share, VM_RAM=64)
        for code in (0, 42):
            guest = (
                'vm-share ls && vm-share pull incoming /tmp/incoming && '
                'vm-share push /tmp/incoming returned && vm-share sync /workspace && '
                'sha256sum "/workspace/incoming/test executable"'
                f' && exit {code}'
            )
            log = evidence / f'run-{code}.log'
            with log.open('w') as stream:
                result = subprocess.run(launcher(mode) + ['--run', guest], env=options,
                                        stdin=subprocess.DEVNULL, stdout=stream,
                                        stderr=subprocess.STDOUT, timeout=180)
            if result.returncode != code or hash_value not in log.read_text(errors='replace'):
                raise RuntimeError(f'{mode} --run expected {code}, returned {result.returncode}: {log}')
            returned = share / 'returned/test executable'
            assert hashlib.sha256(returned.read_bytes()).hexdigest() == hash_value
            assert returned.stat().st_mode & 0o111 and (share / 'returned/empty').is_dir()
        fsck_image(disk / DISK[mode], evidence)


def data_service(dist, evidence):
    with tempfile.TemporaryDirectory(prefix='resolute-data-') as name:
        work = Path(name)
        disk = isolated('ubuntu', dist, work)
        data = work / 'data.raw'
        with data.open('wb') as f:
            f.truncate(16 * 1024 * 1024)
        with session('ubuntu', disk, evidence / 'first.log', VM_RAM=96,
                     VM_NET='off', VM_DATA_DISK=data, VM_INIT_DATA_DISK=1) as guest:
            command(guest, 'cat /proc/mounts', r'/dev/vdb /data ext2')
            command(guest, 'echo data-persist > /data/reboot-marker')
            command(guest, """printf '%s\\n' 'command=trap "echo stopped >> /data/service-stop" TERM; echo started; while true; do /usr/bin/sleep 1; done' > /etc/resolute/services.d/demo.conf""")
            command(guest, 'vm-service start demo')
            command(guest, 'vm-service status demo', 'demo running')
            command(guest, 'vm-service restart demo')
            command(guest, 'vm-service logs demo', r'^started$')
            command(guest, 'vm-service enable demo')
            stop(guest, 'poweroff')
        with session('ubuntu', disk, evidence / 'second.log', VM_RAM=96,
                     VM_NET='off', VM_DATA_DISK=data) as guest:
            command(guest, 'cat /data/reboot-marker', '^data-persist$')
            command(guest, 'cat /data/service-stop', '^stopped$')
            command(guest, 'ls -l /etc/resolute/services.d /run/resolute /run/log')
            command(guest, 'cat /run/log/demo.log', 'started')
            command(guest, 'vm-service status demo', 'demo running')
            command(guest, 'vm-service stop demo')
            command(guest, 'vm-service status demo', 'demo stopped', status=3)
            stop(guest)
        with (evidence / 'e2fsck-data.log').open('w') as log:
            invoke('e2fsck', '-fn', data, stdout=log, stderr=subprocess.STDOUT)
        fsck_image(disk / DISK['ubuntu'], evidence)


def terminal_test(dist, evidence):
    with tempfile.TemporaryDirectory(prefix='resolute-terminal-') as name:
        disk = isolated('pure-rust', dist, Path(name))
        with session('pure-rust', disk, evidence / 'terminal.log', VM_NET='off', VM_RAM=16) as guest:
            guest.send('echo axc\x1b[D\x1b[D\x1b[3~b\r')
            guest.expect(r'(?m)^abc\r*$')
            guest.expect_exact(PROMPT)
            guest.send('\x1b[A\r')
            guest.expect(r'(?m)^abc\r*$')
            guest.expect_exact(PROMPT)
            command(guest, "echo completion-ok > /tmp/example-unique")
            guest.send('cat /tmp/example-u\t\r')
            guest.expect(r'(?m)^completion-ok\r*$')
            guest.expect_exact(PROMPT)
            guest.send('sha256s\t /tmp/example-unique\r')
            guest.expect(r'(?m)^[0-9a-f]{64}  /tmp/example-unique\r*$')
            guest.expect_exact(PROMPT)
            guest.sendline('vi /tmp/ux-vi')
            guest.expect_exact(':w to save')
            guest.send('iRust editor\x1b')
            guest.expect_exact(':w to save')
            guest.send(':wq\r')
            guest.expect_exact(PROMPT)
            command(guest, 'cat /tmp/ux-vi', r'^Rust editor$')
            stop(guest)
        with session('pure-rust', disk, evidence / 'history.log', VM_NET='off', VM_RAM=16) as guest:
            command(guest, 'cat /root/.history', '^cat /tmp/ux-vi$')
            stop(guest)
        fsck_image(disk / DISK['pure-rust'], evidence)


@contextmanager
def serve(mirror, evidence, tls=None):
    class Quiet(SimpleHTTPRequestHandler):
        def log_message(self, message, *args):
            print(message % args, file=log, flush=True)

    with (evidence / 'mirror.log').open('w') as log:
        with ThreadingHTTPServer(('127.0.0.1', 0), partial(Quiet, directory=mirror)) as server:
            if tls is not None:
                server.socket = tls.wrap_socket(server.socket, server_side=True)
            workers = threading.Thread(target=server.serve_forever)
            workers.start()
            try:
                scheme = 'https' if tls is not None else 'http'
                yield f'{scheme}://10.0.2.2:{server.server_port}'
            finally:
                server.shutdown()
                workers.join()


def official_sources(guest, url, components='main universe'):
    command(guest, f"printf 'Types: deb\\nURIs: %s\\nSuites: resolute\\nComponents: {components}\\n"
            "Signed-By: /usr/share/keyrings/ubuntu-archive-keyring.gpg\\n' "
            f'{shlex.quote(url)} > /tmp/ux.sources')
    apt = 'apt -o Dir::Etc::sourcelist=/tmp/ux.sources -o Dir::Etc::sourceparts=-'
    command(guest, f'{apt} update', 'GOODSIG')
    return apt


def stress(dist, evidence, ram, mirror):
    expected = hashlib.sha256(bytes(32 * 1024 * 1024)).hexdigest()
    with tempfile.TemporaryDirectory(prefix='resolute-stress-') as name:
        disk = isolated('ubuntu', dist, Path(name))
        with serve(mirror, evidence) as url:
            with session('ubuntu', disk, evidence / 'first.log', VM_RAM=ram, VM_SMP=4, VM_NET='nat') as guest:
                apt = official_sources(guest, url)
                puts = '; '.join(f'dd if=/dev/zero of=/root/ux-stress-{i} bs=65536 count=512 & p{i}=$!' for i in range(4))
                waits = '; '.join(f'wait "$p{i}"' for i in range(4))
                command(guest, f"/bin/sh -ec '{puts}; {apt} install -y jq tree hello; {waits}; sync'")
                command(guest, 'dpkg-query -W jq tree hello')
                hashes = command(guest, 'sha256sum /root/ux-stress-*')
                if len(re.findall('^' + expected, hashes, re.M)) != 4:
                    raise RuntimeError('initial stress files differ')
                stop(guest)
        with session('ubuntu', disk, evidence / 'reboot.log', VM_RAM=ram, VM_SMP=4, VM_NET='off') as guest:
            hashes = command(guest, 'sha256sum /root/ux-stress-*')
            if len(re.findall('^' + expected, hashes, re.M)) != 4:
                raise RuntimeError('stress files differ after reboot')
            command(guest, 'dpkg-query -W jq tree hello')
            stop(guest)
        fsck_image(disk / DISK['ubuntu'], evidence)


def official_http(dist, evidence, mirror):
    with tempfile.TemporaryDirectory(prefix='resolute-http-') as name:
        disk = isolated('ubuntu', dist, Path(name))
        with serve(mirror, evidence) as url:
            with session('ubuntu', disk, evidence / 'http.log', VM_RAM=32, VM_NET='nat') as guest:
                apt = official_sources(guest, url, 'main')
                command(guest, f'{apt} install -y jq hello')
                command(guest, 'jq --version', r'^jq-')
                command(guest, 'hello', 'Hello, world!')
                stop(guest)
        fsck_image(disk / DISK['ubuntu'], evidence)


def pure_repo(base, work, checks):
    from overlay_ubuntu import extents
    sys.path.insert(0, str(checks))
    try:
        from test_openpgp import sign_fixture
    finally:
        sys.path.pop(0)
    raw, fs, package = (work / 'disk.raw', work / 'root.ext2', work / 'hello-resolute.deb')
    invoke('qemu-img', 'convert', '-f', 'qcow2', '-O', 'raw', base / DISK['pure-rust'], raw)
    _, (offset, count) = extents(raw)
    invoke('dd', f'if={raw}', f'of={fs}', 'bs=4M', f'skip={offset}', f'count={count}',
           'iflag=skip_bytes,count_bytes', 'conv=sparse', 'status=none')
    invoke('debugfs', '-R', f'dump /var/cache/apt/archives/hello-resolute_2.10-1_amd64.deb {package}', fs,
           stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    web = work / 'served'
    (web / 'pool').mkdir(parents=True)
    data = package.read_bytes()
    package_name = 'pool/hello-resolute.deb'
    (web / package_name).write_bytes(data)
    info = subprocess.check_output(['dpkg-deb', '-f', package]).rstrip(b'\n')
    info += f'\nFilename: {package_name}\nSize: {len(data)}\nSHA256: {hashlib.sha256(data).hexdigest()}\n\n'.encode()
    release = ('Origin: Resolute QA\nSuite: check\nCodename: check\n'
               f'Date: {formatdate(usegmt=True)}\nArchitectures: amd64\nComponents: main\nSHA256:\n')
    for path, content in (('main/binary-amd64/Packages', info),
                          ('main/binary-amd64/Packages.gz', compress(info, mtime=0))):
        index = web / 'dists/check' / path
        index.parent.mkdir(parents=True, exist_ok=True)
        index.write_bytes(content)
        release += f' {hashlib.sha256(content).hexdigest()} {len(content)} {path}\n'
    key, signed = sign_fixture(work / 'pgp', release.encode())
    (web / 'dists/check/InRelease').write_bytes(signed)
    return web, key


@contextmanager
def dns_fixture(evidence):
    hostname = 'mirror.resolute.test'
    question = b''.join(bytes([len(label)]) + label.encode() for label in hostname.split('.')) + b'\x00'
    class Handler(BaseRequestHandler):
        def handle(self):
            request, sock = self.request
            if request[12:] != question + b'\x00\x01\x00\x01':
                return
            print(f'A {hostname} -> 10.0.2.2', file=log, flush=True)
            header = request[:2] + struct.pack('!5H', 0x8180, 1, 1, 0, 0)
            answer = struct.pack('!HHHIH4B', 0xc00c, 1, 1, 5, 4, 10, 0, 2, 2)
            sock.sendto(header + request[12:] + answer, self.client_address)
    with (evidence / 'dns.log').open('w') as log, UDPServer(('127.0.0.1', 53), Handler) as server:
        thread = threading.Thread(target=server.serve_forever)
        thread.start()
        try:
            yield hostname
        finally:
            server.shutdown()
            thread.join()


def local_tls(mode, dist, evidence, mirror, checks):
    with tempfile.TemporaryDirectory(prefix='resolute-tls-local-') as name:
        work = Path(name)
        disk = isolated(mode, dist, work)
        share = work / 'share'
        share.mkdir()
        ca, ca_key = share / 'ca.crt', work / 'ca-private.pem'
        cert, key, csr = work / 'server.crt', work / 'server-private.pem', work / 'server.csr'
        extension = work / 'extensions'
        extension.write_text('subjectAltName=DNS:mirror.resolute.test\nbasicConstraints=critical,CA:FALSE\nextendedKeyUsage=serverAuth\n')
        quiet = {'stdout': subprocess.DEVNULL, 'stderr': subprocess.DEVNULL}
        invoke('openssl', 'req', '-x509', '-newkey', 'rsa:2048', '-noenc', '-batch', '-days', '2',
               '-subj', '/CN=Resolute TLS QA CA', '-addext', 'basicConstraints=critical,CA:TRUE',
               '-keyout', ca_key, '-out', ca, **quiet)
        invoke('openssl', 'req', '-new', '-newkey', 'rsa:2048', '-noenc', '-batch',
               '-subj', '/CN=mirror.resolute.test', '-keyout', key, '-out', csr, **quiet)
        invoke('openssl', 'x509', '-req', '-in', csr, '-CA', ca, '-CAkey', ca_key,
               '-CAcreateserial', '-days', '2', '-extfile', extension, '-out', cert, **quiet)
        tls = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        tls.minimum_version = tls.maximum_version = ssl.TLSVersion.TLSv1_3
        tls.load_cert_chain(cert, key)
        if mode == 'pure-rust':
            web, public_key = pure_repo(dist, work, checks)
            (share / 'test.asc').write_text(public_key)
        else:
            web = mirror
        with serve(web, evidence, tls) as address, dns_fixture(evidence) as hostname:
            url = address.replace('10.0.2.2', hostname)
            memory = 32 if mode == 'pure-rust' else 64
            with session(mode, disk, evidence / 'tls13.log', VM_RAM=memory, VM_NET='nat', VM_SHARE=share) as guest:
                command(guest, "printf 'nameserver 10.0.2.2\\n' > /etc/resolv.conf")
                command(guest, 'mkdir -p /etc/ssl/certs')
                command(guest, 'vm-share pull ca.crt /etc/ssl/certs/ca-certificates.crt')
                if mode == 'pure-rust':
                    command(guest, 'vm-share pull test.asc /etc/apt/test.asc')
                    release = web / 'dists/check/InRelease'
                    checksum = hashlib.sha256(release.read_bytes()).hexdigest()
                    command(guest, f'fetch -I --retry 0 {url}/dists/check/InRelease', r'^HTTP/1\.[01] 200')
                    command(guest, f'fetch --sha256 {checksum} -o /tmp/verified {url}/dists/check/InRelease')
                    command(guest, 'sha256sum /tmp/verified', '^' + checksum)
                    command(guest, f"printf 'deb [signed-by=/etc/apt/test.asc] {url} check main\\n' > /etc/apt/sources.list")
                    command(guest, 'apt-get update', 'GOODSIG')
                    command(guest, 'rm -f /var/cache/apt/archives/hello-resolute_2.10-1_amd64.deb')
                    command(guest, 'apt-get install -y hello-resolute')
                    command(guest, 'hello', 'Hello')
                else:
                    command(guest, f'fetch {url}/dists/resolute/InRelease /tmp/tls-release')
                    command(guest, 'gpgv --keyring /usr/share/keyrings/ubuntu-archive-keyring.gpg /tmp/tls-release', 'Good signature')
                stop(guest)
        fsck_image(disk / DISK[mode], evidence)


def public_tls(mode, dist, evidence):
    with tempfile.TemporaryDirectory(prefix='resolute-tls-') as name:
        disk = isolated(mode, dist, Path(name))
        memory = 32 if mode == 'pure-rust' else 64
        with session(mode, disk, evidence / 'public-tls.log', VM_RAM=memory, VM_NET='nat') as guest:
            url = 'https://archive.ubuntu.com/ubuntu/dists/resolute/InRelease'
            command(guest, f'fetch {url} /tmp/public-InRelease')
            command(guest, 'head -n 1 /tmp/public-InRelease', 'PGP SIGNED MESSAGE')
            if mode == 'pure-rust':
                command(guest, f'fetch --retry 0 -I {url}', r'^HTTP/1\.[01] 200')
            stop(guest)
        fsck_image(disk / DISK[mode], evidence)


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--ubuntu', required=True, type=Path)
    ap.add_argument('--pure', required=True, type=Path)
    ap.add_argument('--evidence', required=True, type=Path)
    ap.add_argument('--mirror', type=Path, help='local copy of the official Ubuntu signed archive')
    ap.add_argument('--only', action='append', help='run named checks only')
    args = ap.parse_args()

    checks = {}
    def add(name, function, *params):
        checks[name] = lambda: function(*params, args.evidence / name)
    def add_memory(mode, dist, ram):
        name = f'{mode}-{ram}m'
        checks[name] = lambda: with_memory(mode, dist, args.evidence / name, ram)
    for mode, dist, memory in (('ubuntu', args.ubuntu, (24, 32, 48)), ('pure-rust', args.pure, (12, 16, 24))):
        for ram in memory:
            add_memory(mode, dist, ram)
        add(f'{mode}-bridge', run_bridge, mode, dist)
        add(f'{mode}-public-tls', public_tls, mode, dist)
    add('terminal', terminal_test, args.pure)
    add('data-service', data_service, args.ubuntu)
    def mirror_required(function, *params):
        if not args.mirror:
            raise RuntimeError('provide --mirror to verify official signatures')
        function(*params)
    checks['ubuntu-http-32m'] = lambda: mirror_required(
        official_http, args.ubuntu, args.evidence / 'ubuntu-http-32m', args.mirror)
    checks['ubuntu-local-tls'] = lambda: mirror_required(
        local_tls, 'ubuntu', args.ubuntu, args.evidence / 'ubuntu-local-tls', args.mirror, args.ubuntu / 'checks')
    checks['pure-rust-local-tls'] = lambda: local_tls(
        'pure-rust', args.pure, args.evidence / 'pure-rust-local-tls', args.mirror, args.ubuntu / 'checks')

    for ram in (512, 1024):
        name = f'heavy-{ram}m'
        def run_stress(ram=ram, name=name):
            if args.mirror is None:
                raise RuntimeError('provide --mirror to verify the official signed install')
            stress(args.ubuntu, args.evidence / name, ram, args.mirror)
        checks[name] = run_stress

    subset = args.only or checks
    for name in subset:
        if name not in checks:
            ap.error(f'unknown test: {name}')
    failed = False
    for name in subset:
        (args.evidence / name).mkdir(parents=True, exist_ok=True)
        try:
            checks[name]()
            print(f'PASS {name}', flush=True)
        except (AssertionError, OSError, RuntimeError, subprocess.SubprocessError, pexpect.ExceptionPexpect) as error:
            print(f'FAIL {name}: {error}', flush=True)
            failed = True
    return int(failed)


if __name__ == '__main__':
    sys.exit(main())
