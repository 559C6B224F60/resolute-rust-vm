#!/usr/bin/env python3
"""Exercise the default Rust APT entry points and dependency transactions in QEMU."""
import argparse
from email.utils import formatdate
from functools import partial
from gzip import compress
from hashlib import sha256
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import runpy
import subprocess
import tempfile
import threading


def make_archive(web, source, suite, version, sign_fixture, architecture='amd64'):
    release_dir = web / 'dists' / suite
    index_dir = release_dir / f'main/binary-{architecture}'
    index_dir.mkdir(parents=True)
    pool = Path('pool') / suite
    (web / pool).mkdir(parents=True)
    records = []
    specs = {
        'rv-provider': ('1', 'Provides: rv-virtual (= 3)\n'),
        'rv-client': (version, 'Depends: rv-virtual (>= 3)\n'),
        'rv-conflict': ('1', 'Conflicts: rv-provider\n'),
        'rv-breaks': ('1', 'Breaks: rv-provider (<< 2)\n'),
    }
    for pkg, (ver, extra) in specs.items():
        folder = source / f'{pkg}-{ver}-{suite}'
        (folder / 'DEBIAN').mkdir(parents=True)
        metadata = (f'Package: {pkg}\nVersion: {ver}\nArchitecture: all\n'
                    'Maintainer: Resolute QA <qa@example.invalid>\n'
                    f'Description: Rust APT QA fixture {pkg}\n{extra}')
        (folder / 'DEBIAN/control').write_text(metadata)
        binary = folder / 'usr/bin' / pkg
        binary.parent.mkdir(parents=True)
        binary.write_text(f'#!/bin/sh\necho {pkg}-{ver}\n')
        binary.chmod(0o755)
        rel = pool / f'{pkg}_{ver}_all.deb'
        subprocess.run(['dpkg-deb', '--root-owner-group', '-Zgzip', '-b', folder, web / rel],
                       check=True, stdout=subprocess.DEVNULL)
        package = (web / rel).read_bytes()
        records.append(metadata + f'Filename: {rel}\nSize: {len(package)}\nSHA256: {sha256(package).hexdigest()}\n\n')
    index = compress(''.join(records).encode(), mtime=0)
    (index_dir / 'Packages.gz').write_bytes(index)
    release = (f'Origin: Resolute QA\nSuite: {suite}\nCodename: {suite}\n'
               f'Date: {formatdate(usegmt=True)}\nArchitectures: {architecture}\nComponents: main\n'
               f'SHA256:\n {sha256(index).hexdigest()} {len(index)} main/binary-{architecture}/Packages.gz\n')
    public, signature = sign_fixture(source / f'signing-{suite}', release.encode())
    (web / f'{suite}.asc').write_text(public)
    (release_dir / 'InRelease').write_bytes(signature)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('archive_verifier', type=Path, help='path to 复验/verify_ubuntu.py')
    parser.add_argument('--arch', choices=('amd64', 'arm64'), default='amd64')
    args = parser.parse_args()
    qa = runpy.run_path(str(args.archive_verifier))
    runner = qa['run_cmd']
    signer = runner.__globals__['sign_fixture']
    with tempfile.TemporaryDirectory() as scratch:
        root = Path(scratch)
        web = root / 'repo'
        make_archive(web, root, 'check', '1', signer, args.arch)
        make_archive(web, root, 'check-next', '2', signer, args.arch)
        http = partial(SimpleHTTPRequestHandler, directory=web)
        with ThreadingHTTPServer(('127.0.0.1', 0), http) as server:
            threading.Thread(target=server.serve_forever, daemon=True).start()
            url = f'http://10.0.2.2:{server.server_port}'
            disk = root / 'verify.qcow2'
            qa['create_overlay'](disk)
            guest = qa['guest'](disk)
            try:
                steps = [
                    ('apt-get --version', 0, 'resolute-apt'),
                    ('rm -f /etc/apt/sources.list.d/ubuntu.sources /etc/apt/sources.list.d/*.list /etc/apt/sources.list.d/*.sources'
                     ' && test ! -e /etc/apt/sources.list.d/ubuntu.sources', 0, None),
                    (f'/usr/lib/apt/apt-helper download-file {url}/check.asc /tmp/qa.asc', 0, None),
                    (f'fetch {url}/check.asc /tmp/qa-fetch.asc', 0, None),
                    ('cmp /tmp/qa.asc /tmp/qa-fetch.asc', 0, None),
                    (f"echo 'deb [signed-by=/tmp/qa.asc] {url} check main' > /etc/apt/sources.list", 0, None),
                    ('apt-get update', 0, 'GOODSIG'),
                    ("apt-get search '^rv-client$'", 0, 'rv-client - Rust APT QA fixture rv-client'),
                    ('apt-cache show rv-client', 0, 'Depends: rv-virtual (>= 3)'),
                    ('apt-get -s install rv-client', 0, 'Inst rv-provider (1)'),
                    ('apt-get -y install rv-client && rv-client', 0, 'rv-client-1'),
                    ('apt-get -s install rv-conflict', 100, 'Unable to resolve'),
                    ('apt-get -s install rv-breaks', 100, 'Unable to resolve'),
                    ('apt-get -s remove rv-provider', 100, 'blocked by installed dependencies'),
                    (f'/usr/lib/apt/apt-helper download-file {url}/check-next.asc /tmp/qa-next.asc', 0, None),
                    (': > /etc/apt/sources.list', 0, None),
                    (f"printf 'Types: deb\\nURIs: {url}\\nSuites: check-next\\nComponents: main\\nSigned-By: /tmp/qa-next.asc\\n' > /etc/apt/sources.list.d/qa.sources", 0, None),
                    ('apt-get update', 0, 'GOODSIG'),
                    ('apt-get -s upgrade', 0, 'Inst rv-client (2)'),
                    ('apt-get -y upgrade && rv-client', 0, 'rv-client-2'),
                    ('apt-get -s remove rv-client && rv-client', 0, 'rv-client-2'),
                    ('apt-get -y remove rv-client', 0, 'Removing rv-client'),
                    ('apt-get -s autoremove && rv-provider', 0, 'Remv rv-provider'),
                    ('apt-get -y autoremove', 0, 'Removing rv-provider'),
                    ('apt-get clean && test ! -e /var/cache/apt/archives/rv-client_2_all.deb', 0, None),
                    ('test ! -e /usr/bin/rv-provider && test ! -e /usr/bin/rv-client', 0, None),
                ]
                for cmd, rc, marker in steps:
                    print(f'$ {cmd}', flush=True)
                    print(runner(guest, cmd, rc, marker), flush=True)
                qa['shutdown'](guest)
            finally:
                guest.close(force=True)
        qa['verify_fs'](disk, root)
        print('PASS Rust APT commands, both source formats, versioned Provides, Conflicts and Breaks, upgrade and autoremove', flush=True)


if __name__ == '__main__':
    main()
