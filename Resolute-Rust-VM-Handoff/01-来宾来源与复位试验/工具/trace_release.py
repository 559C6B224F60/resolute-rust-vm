"""Trace both original release paths without writing to the release disk."""
import os
import re
import shlex
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

import pexpect

release, evidence = (Path(arg).resolve() for arg in sys.argv[1:])
base_disk = release / 'resolute-rust.qcow2'
real_qemu = shutil.which('qemu-system-x86_64')
for mode, ram in [('direct', 32), ('uefi', 96)]:
    with tempfile.TemporaryDirectory(prefix='resolute-source-audit-') as temp:
        folder = Path(temp)
        for item in ('start-linux.sh', 'resolute-kernel', 'firmware'):
            (folder / item).symlink_to(release / item)
        overlay = folder / base_disk.name
        subprocess.run(['qemu-img', 'create', '-q', '-f', 'qcow2', '-F', 'qcow2',
                        '-b', base_disk, overlay], check=True)
        wrapper = folder / 'trace-qemu'
        trace_path = evidence / f'{mode}-instructions.full'
        open_path = evidence / f'{mode}-opened.full'
        argv = ['strace', '-qq', '-f', '-e', 'trace=openat', '-o', open_path, real_qemu,
                '-d', 'cpu_reset,in_asm', '-D', trace_path]
        wrapper.write_text('#!/bin/sh\nexec ' + shlex.join(map(str, argv)) + ' "$@"\n')
        wrapper.chmod(0o755)
        env = dict(os.environ, QEMU_BIN=str(wrapper), VM_BOOT=mode, VM_RAM=str(ram),
                   VM_ACCEL='tcg', VM_NET='off')
        with (evidence / f'{mode}-boot.log').open('w') as log:
            vm = pexpect.spawn('sh', ['start-linux.sh'], env=env, cwd=temp, echo=False,
                               encoding='utf-8', codec_errors='replace', timeout=100)
            vm.logfile_read = log
            try:
                vm.expect_exact('resolute# ')
                command = ('printf "\\nPID1="; readlink /proc/1/exe; '
                           'printf "SHELL_EXE="; readlink /proc/$$/exe; '
                           'printf "BIN_SH="; readlink -f /bin/sh; '
                           'grep "\\[vdso\\]" /proc/$$/maps; vm-status')
                if mode == 'uefi':
                    vm.sendline(command)
                    vm.expect_exact('resolute# ')
                vm.sendline('exit')
                vm.expect_exact('Syncing virtual disk. Powering off.')
                vm.expect(pexpect.EOF)
                vm.close()
                assert vm.exitstatus == 0, vm.exitstatus
            finally:
                if vm.isalive():
                    vm.close(force=True)
        subprocess.run(['qemu-img', 'check', '-q', overlay], check=True)
        files = ['bios-256k.bin', 'vgabios-stdvga.bin', 'multiboot.bin', 'multiboot_dma.bin',
                 'OVMF_CODE_4M.fd','OVMF_VARS_4M.fd','state/vars.fd','resolute-kernel']
        with open_path.open() as f, (evidence / f'{mode}-opened.log').open('w') as summary:
            for line in f:
                if any(file in line for file in files) and not line.rstrip().endswith('ENOENT (No such file or directory)'):
                    summary.write(line)
        with trace_path.open() as f, (evidence / f'{mode}-instructions.log').open('w') as summary:
            logged = 0
            for line in f:
                if ('0xfffffff0:' in line or re.search(r'0x000c000[0-9a-f]:', line)
                        or '0x01001248:' in line or '0x00100000:' in line):
                    summary.write(line)
                    logged += 1
                    if logged >= 100:
                        break
        print(f'PASS {mode} {ram} MiB, clean overlay', flush=True)
