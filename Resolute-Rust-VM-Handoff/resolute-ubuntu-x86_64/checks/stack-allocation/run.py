"""Run the fixture probe on a disposable qcow2 layer through the project's guest harness."""
from hashlib import sha256
from pathlib import Path
import subprocess
import sys
import tempfile

project, disk, kernel = (Path(arg).resolve() for arg in sys.argv[1:])
sys.path.insert(0, str(project / 'checks'))
from acceptance import boot, http

with tempfile.TemporaryDirectory(prefix='resolute-stack-qa-') as tmp:
    vm = Path(tmp)
    (vm / 'start-linux.sh').symlink_to(project / 'start-linux.sh')
    (vm / 'resolute-kernel').symlink_to(kernel)
    subprocess.run(['qemu-img', 'create', '-q', '-f', 'qcow2', '-F', 'qcow2', '-b', disk,
                    vm / 'resolute-rust.qcow2'], check=True)
    wrapper = vm / 'qa-qemu'
    wrapper.write_text('#!/bin/sh\nexec "$QA_QEMU" -pidfile "$QA_PID" "$@"\n')
    wrapper.chmod(0o755)
    publication = vm / 'publication'
    publication.mkdir()
    probe = publication / 'probe'
    subprocess.run(['rustc', '--edition=2021', '-C', 'opt-level=s', '-C', 'strip=symbols',
                    Path(__file__).with_name('probe.rs'), '-o', probe], check=True)
    digest = sha256(probe.read_bytes()).hexdigest()
    with http(publication) as url, boot(vm, ram=96, firmware='direct', network='nat') as guest:
        guest.run(f'/usr/lib/apt/apt-helper download-file {url}/probe /tmp/stack-probe SHA256:{digest} && chmod 755 /tmp/stack-probe')
        print(guest.run('/tmp/stack-probe', 'process and thread retry succeeded'))
        guest.run('test -z "$(dpkg --audit)" && /bin/true')
    subprocess.run(['qemu-img', 'check', '-q', vm / 'resolute-rust.qcow2'], check=True)
