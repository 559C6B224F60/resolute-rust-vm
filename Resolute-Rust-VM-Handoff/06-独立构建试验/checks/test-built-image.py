"""Test a newly built disk, loader, packages and vDSO through the v0.7 harness."""
import argparse
from hashlib import file_digest
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

def digest(path):
    with path.open('rb') as stream:
        return file_digest(stream, 'sha256').hexdigest()

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('build', type=Path)
parser.add_argument('--dpkg', type=Path, required=True)
parser.add_argument('--hello-deb', type=Path, required=True)
args = parser.parse_args()
build = args.build.resolve()
image = build / 'image'
project = Path(__file__).resolve().parents[1]
disk = image / 'resolute-rust.qcow2'
before = digest(disk)
with tempfile.TemporaryDirectory(prefix='resolute-build-qa-') as tmp:
    root = Path(tmp)
    # acceptance.py computes BASE from its own resolved file location.
    # A symlink to the original checks directory would test the release disk.
    shutil.copytree(project / 'checks', root / 'checks')
    for name in ('resolute-rust.qcow2', 'resolute-kernel'):
        (root / name).symlink_to(image / name)
    (root / 'start-linux.sh').symlink_to(project / 'start-linux.sh')
    (root / 'firmware').mkdir()
    for name in ('OVMF_CODE_4M.fd', 'OVMF_VARS_4M.fd'):
        (root / 'firmware' / name).symlink_to(project / 'firmware' / name)
    (root / 'firmware/BOOTX64.EFI').symlink_to(image / 'BOOTX64.EFI')
    (root / 'kernel').mkdir()
    (root / 'kernel/vdso').symlink_to(build / 'deps/linux_vdso')
    (root / 'userspace').mkdir()
    (root / 'userspace/packages').symlink_to(image / 'packages')
    print(f'Under test: {disk}\nSHA-256: {before}', flush=True)
    subprocess.run([sys.executable, '-Bu', root / 'checks/acceptance.py', 'all',
                    '--dpkg', args.dpkg.resolve(), '--hello-deb', args.hello_deb.resolve()], check=True)
    subprocess.run([sys.executable, '-B', root / 'checks/uefi-integrity.py'], check=True)
    subprocess.run(['qemu-img', 'check', '-q', disk], check=True)
if digest(disk) != before:
    raise RuntimeError('The base disk changed during testing')
print(f'PASS original build disk SHA-256 preserved: {before}')
