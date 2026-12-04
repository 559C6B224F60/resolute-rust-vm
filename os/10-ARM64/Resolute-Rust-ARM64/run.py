"""Launch the supplied ARM64 Rust firmware on its documented board."""
import argparse
import os
from pathlib import Path
import shutil
import subprocess

ROOT = Path(__file__).resolve().parent
ROM = ROOT / 'firmware' / 'resolute-arm64.rom'
DISK = ROOT / 'notes.raw'


def locate_qemu():
    name = os.environ.get('QEMU_SYSTEM_AARCH64', 'qemu-system-aarch64')
    found = shutil.which(name)
    if found:
        return found
    if os.name == 'nt' and name == 'qemu-system-aarch64':
        for directory in ('ProgramFiles', 'ProgramFiles(x86)'):
            if os.environ.get(directory):
                candidate = Path(os.environ[directory]) / 'qemu' / 'qemu-system-aarch64.exe'
                if candidate.is_file():
                    return str(candidate)
    raise SystemExit('Missing qemu-system-aarch64. Install QEMU with the virt-10.0 board or set QEMU_SYSTEM_AARCH64 to its executable.')


def board(executable, rom=ROM, disk=DISK, memory_mib=8):
    args = [executable, '-machine', 'virt-10.0,secure=off,virtualization=off,gic-version=2',
            '-accel', 'tcg', '-cpu', 'cortex-a53', '-m', f'{memory_mib}M', '-smp', '1',
            '-nodefaults', '-no-user-config', '-display', 'none', '-nic', 'none', '-bios', str(rom)]
    if disk is not None:
        path = str(Path(disk).resolve()).replace(',', ',,')
        args.extend(['-global', 'virtio-mmio.force-legacy=false', '-drive',
                     'if=none,id=notes,format=raw,cache=writeback,file=' + path,
                     '-device', 'virtio-blk-device,drive=notes'])
    return args


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    media = parser.add_mutually_exclusive_group()
    media.add_argument('--disk', type=Path, default=DISK, help='existing private notes disk')
    media.add_argument('--no-disk', action='store_true', help='start the console without storage')
    parser.add_argument('--ram', choices=(8, 16, 32, 64), type=int, default=8, help='guest RAM in MiB (default 8)')
    args = parser.parse_args()
    disk = None if args.no_disk else args.disk
    if not ROM.is_file() or (disk is not None and not disk.is_file()):
        parser.error('Missing firmware or notes disk. Extract the full ZIP before launching.')
    cmd = board(locate_qemu(), ROM, disk, args.ram)
    cmd.extend(['-monitor', 'none', '-chardev', 'stdio,id=term,signal=on', '-serial', 'chardev:term'])
    try:
        return subprocess.call(cmd)
    except KeyboardInterrupt:
        return 130


if __name__ == '__main__':
    raise SystemExit(main())
