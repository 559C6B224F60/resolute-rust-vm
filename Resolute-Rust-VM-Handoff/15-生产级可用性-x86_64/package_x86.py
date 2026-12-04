#!/usr/bin/env python3
"""Package the two staged x86 distributions and verify the archive against SHA-256."""

import argparse
import hashlib
from pathlib import Path
import shutil
import tempfile
from zipfile import ZIP_DEFLATED, ZipFile

UX = Path(__file__).resolve().parent
ROOT = UX.parent.parent
NAME = 'Resolute-Rust-VM-v3.0-x86_64.zip'


def digest(stream):
    return hashlib.file_digest(stream, 'sha256').hexdigest()


def package(images, destination):
    destination.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='resolute-package-', dir=destination) as name:
        stage = Path(name)
        files = ['使用指南-x86_64.md']
        for launcher in ('start-macos-x86-ubuntu.sh', 'start-macos-x86-pure-rust.sh'):
            files += [launcher, f'scripts/{launcher}']
        files += [str((UX / name).relative_to(ROOT)) for name in ('launch.sh', 'host_control.py')]
        for path in files:
            output = stage / path
            output.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(ROOT / path, output)
        for flavor, disk in (('ubuntu', 'resolute-rust.qcow2'), ('pure-rust', 'resolute-pure-rust.qcow2')):
            name = f'resolute-{flavor}-x86_64'
            folder = stage / 'Resolute-Rust-VM-Handoff' / name
            folder.mkdir(parents=True)
            for path in (disk, 'bios.bin', 'BOOTX64.EFI', 'resolute-kernel'):
                shutil.copy2(images / name / path, folder / path)
            shutil.copytree(images / name / 'firmware', folder / 'firmware')
        checksums = {}
        for path in sorted(stage.rglob('*')):
            if path.is_file():
                with path.open('rb') as file:
                    checksums[str(path.relative_to(stage))] = digest(file)
        manifest = stage / 'SHA256SUMS-x86_64'
        manifest.write_text(''.join(f'{sha}  {path}\n' for path, sha in checksums.items()))
        archive = stage / NAME
        with ZipFile(archive, 'w', ZIP_DEFLATED, compresslevel=6) as zip_out:
            for path in [*checksums, manifest.name]:
                zip_out.write(stage / path, path)
        with ZipFile(archive) as result:
            if result.testzip():
                raise ValueError('archive integrity check failed')
            for path, expected in checksums.items():
                with result.open(path) as member:
                    if digest(member) != expected:
                        raise ValueError(f'archive checksum mismatch: {path}')
        with archive.open('rb') as file:
            sha = digest(file)
        (destination / f'{NAME}.sha256').write_text(f'{sha}  {NAME}\n')
        archive.replace(destination / NAME)
        manifest.replace(destination / manifest.name)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('images', type=Path)
    parser.add_argument('destination', type=Path)
    package(**vars(parser.parse_args()))
