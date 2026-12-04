"""Verify runtime paths in a release overlay. No writes go to the release."""
import os
import subprocess
import sys
import tempfile
from hashlib import sha256
from pathlib import Path

release, inputs = (Path(p).resolve() for p in sys.argv[1:])
sys.path.insert(0, str(release / 'checks'))
from acceptance import boot, http
from signed_repo import make_repo

with tempfile.TemporaryDirectory(prefix='resolute-userspace-audit-') as temp:
    folder = Path(temp)
    for item in ('start-linux.sh', 'resolute-kernel', 'firmware'):
        (folder / item).symlink_to(release / item)
    image = folder / 'resolute-rust.qcow2'
    subprocess.run(['qemu-img', 'create', '-q', '-f', 'qcow2', '-F', 'qcow2',
                    '-b', release / image.name, image], check=True)
    wrapper = folder / 'qa-qemu'
    wrapper.write_text('#!/bin/sh\nexec "$QA_QEMU" -pidfile "$QA_PID" "$@"\n')
    wrapper.chmod(0o755)
    pkg = inputs / 'hello_2.10-5build1_amd64.deb'
    site = make_repo(folder, pkg)
    probe = site / 'vdso-probe'
    env = dict(os.environ,VDSO_ELF=str(release/'kernel/vdso/vdso_x86_64.so'))
    subprocess.run(['rustc','--edition','2021','-C','opt-level=s','-C','strip=symbols',
                    release/'checks/vdso-probe.rs','-o',probe], env=env, check=True)
    with http(site) as url, boot(folder, ram=96, firmware='uefi', network='nat') as guest:
        for cmd in ('readlink /proc/1/exe', 'readlink /proc/$$/exe', 'readlink -f /bin/sh',
                    'readlink -f /usr/lib64/ld-linux-x86-64.so.2', 'dpkg-divert --list'):
            print(cmd, flush=True)
            print(guest.run(cmd), flush=True)
        for file in ('test-key.asc', 'vdso-probe'):
            digest = sha256((site / file).read_bytes()).hexdigest()
            guest.run(f'/usr/lib/apt/apt-helper download-file {url}/{file} /tmp/{file} SHA256:{digest} && chmod 0755 /tmp/{file}')
        print(guest.run('/tmp/vdso-probe', 'VDSO-PASS'), flush=True)
        guest.run(f"printf '%s\\n' 'deb [signed-by=/tmp/test-key.asc] {url}/repo check main' > /tmp/audit.list")
        args = '-o Dir::Etc::sourcelist=/tmp/audit.list -o Dir::Etc::sourceparts=- -o Acquire::Languages=none'
        print(guest.run(f'apt-get {args} -o APT::Update::Error-Mode=any -o Debug::Acquire::gpgv=true update'),
              flush=True)
        guest.run('rm -f /var/cache/apt/archives/hello_2.10-5build1_amd64.deb')
        guest.run(f'LD_DEBUG=libs apt-get {args} -s install hello >/tmp/plan 2>/tmp/dynamic')
        print(guest.run("grep 'calling init:' /tmp/dynamic | head -20", 'libxxhash.so.0'), flush=True)
        print(guest.run(f'RESOLUTE_DEB_TRACE=1 apt-get {args} -y install hello && hello && test -z "$(dpkg --audit)"',
                        'Hello, world!'), flush=True)
        guest.run('mv /usr/local/bin/yash3 /root/audit-yash3 && sync')
    with boot(folder, ram=64, firmware='uefi', recovery=True) as guest:
        print('Recovery with Yash missing:', guest.run('readlink /proc/$$/exe', '/usr/bin/dash'), flush=True)
        guest.run('mv /usr/bin/dash /root/audit-dash && sync')
    with boot(folder, ram=64, firmware='uefi', recovery=True) as guest:
        guest.p.sendline("bind 'set enable-bracketed-paste off'")
        guest.p.expect_exact(guest.prompt)
        print('Recovery with Yash and Dash missing:', guest.run('readlink /proc/$$/exe', '/usr/bin/bash'), flush=True)
        guest.run('mv /root/audit-yash3 /usr/local/bin/yash3 && mv /root/audit-dash /usr/bin/dash && sync')
    with boot(folder, ram=64, firmware='uefi') as guest:
        print('Restored:', guest.run('readlink /proc/$$/exe', '/usr/local/bin/yash3'), flush=True)
    subprocess.run(['qemu-img', 'check', '-q', image], check=True)
