#!/usr/bin/env python3
"""Stage an x86 UX overlay onto the checked-out Ubuntu image without mounting it."""

import argparse
from pathlib import Path
import shutil
import struct
import subprocess
import tempfile

UX = Path(__file__).resolve().parent


def run(*args):
    subprocess.run(args, check=True)


def extents(disk):
    with disk.open('rb') as stream:
        stream.seek(512)
        if stream.read(8) != b'EFI PART':
            raise ValueError('image does not have the expected GPT header')
        for part in range(2):
            stream.seek(1024 + part * 128 + 32)
            first, last = struct.unpack('<QQ', stream.read(16))
            if first < 34 or last < first or last * 512 >= disk.stat().st_size:
                raise ValueError('invalid GPT partition bounds')
            yield first * 512, (last - first + 1) * 512


def overlay_commands(overlay):
    def quote(path):
        return '"' + str(path).replace('"', '\\"') + '"'

    for path in sorted(overlay.rglob('*')):
        target = quote('/' / path.relative_to(overlay))
        if path.is_symlink():
            yield f'rm {target}'
            yield f'symlink {target} {quote(path.readlink())}'
        elif path.is_dir():
            yield f'mkdir {target}'
        else:
            yield f'rm {target}'
            yield f'write {quote(path)} {target}'
            yield f'set_inode_field {target} uid 0'
            yield f'set_inode_field {target} gid 0'


def build(base, boot, binaries, yash, destination):
    if destination.exists() or destination.is_symlink():
        raise ValueError(f'destination exists: {destination}')
    destination.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='resolute-image-') as scratch:
        scratch = Path(scratch)
        disk = scratch / 'disk.raw'
        fs = scratch / 'root.ext2'
        esp = scratch / 'esp.fat'
        stage = scratch / 'distribution'
        overlay = scratch / 'overlay'
        name = 'resolute-rust.qcow2'
        run('qemu-img', 'convert', '-f', 'qcow2', '-O', 'raw', base / name, disk)
        (esp_offset, esp_size), (root_offset, root_size) = extents(disk)
        run('dd', f'if={disk}', f'of={fs}', 'bs=4M', f'skip={root_offset}', f'count={root_size}',
            'iflag=skip_bytes,count_bytes', 'conv=sparse', 'status=none')
        run('bash', UX / 'install_overlay.sh', 'ubuntu', overlay, binaries, yash)
        commands = scratch / 'debugfs.commands'
        commands.write_text('\n'.join(overlay_commands(overlay)) + '\n')
        result = subprocess.run(['debugfs', '-w', '-f', commands, fs], check=True, text=True, capture_output=True)
        for line in result.stderr.splitlines():
            if not any(accepted in line for accepted in
                       ('debugfs ', 'Ext2 file already exists', 'Ext2 directory already exists', 'File not found by ext2_lookup')):
                raise RuntimeError(line)
        run('e2fsck', '-fn', fs)
        with esp.open('wb') as stream:
            stream.truncate(esp_size)
        run('mformat', '-i', esp, '-F', '-v', 'RESOLUTE', '::')
        run('mmd', '-i', esp, '::/EFI', '::/EFI/BOOT')
        run('mcopy', '-i', esp, boot / 'BOOTX64.EFI', '::/EFI/BOOT/BOOTX64.EFI')
        run('mcopy', '-i', esp, boot / 'kernel.elf', '::/kernel')
        for image, offset in ((fs, root_offset), (esp, esp_offset)):
            run('dd', f'if={image}', f'of={disk}', 'bs=4M', f'seek={offset}', 'oflag=seek_bytes',
                'conv=notrunc', 'status=none')
        omitted = {name, 'SHA256SUMS-RUST-BUILD'}
        shutil.copytree(base, stage, ignore=lambda *_: omitted)
        for artifact in ('bios.bin', 'resolute-kernel', 'BOOTX64.EFI'):
            shutil.copyfile(boot / artifact, stage / artifact)
        shutil.copyfile(boot / 'BOOTX64.EFI', stage / 'firmware/BOOTX64.EFI')
        run('qemu-img', 'convert', '-c', '-f', 'raw', '-O', 'qcow2', disk, stage / name)
        run('qemu-img', 'check', '-q', stage / name)
        shutil.move(stage, destination)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('base', type=Path)
    parser.add_argument('boot', type=Path)
    parser.add_argument('binaries', type=Path)
    parser.add_argument('yash', type=Path)
    parser.add_argument('destination', type=Path)
    build(**vars(parser.parse_args()))
