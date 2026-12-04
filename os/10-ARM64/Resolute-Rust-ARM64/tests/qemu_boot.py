"""Real QEMU cold boot, serial console and persistence acceptance (POSIX host)."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import shutil
import os
import select
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
from run import board, locate_qemu
from board import note


class QMP:
    def __init__(self, child):
        self.read_fd = child.stdout.fileno()
        self.writer = child.stdin
        self.pending = bytearray()
        assert 'QMP' in self.response()
        self.send('qmp_capabilities')

    def response(self):
        deadline = time.monotonic() + 10
        while True:
            while b'\n' not in self.pending:
                self.pending.extend(receive(self.read_fd, deadline, 'QMP'))
            line, _, tail = self.pending.partition(b'\n')
            self.pending = bytearray(tail)
            item = json.loads(line)
            if 'event' not in item:
                return item

    def send(self, operation, args=None):
        message = {'execute':operation}
        if args is not None:
            message['arguments'] = args
        self.writer.write(json.dumps(message).encode() + b'\n')
        self.writer.flush()
        reply = self.response()
        if 'error' in reply:
            raise RuntimeError(reply['error'])
        return reply['return']

    def registers(self):
        return self.send('human-monitor-command', {'command-line':'info registers'})


def register(dump, name):
    value = re.search(r'\b' + name + r'\s*=\s*([\da-fA-F]+)', dump, re.I)
    if not value:
        raise ValueError(f'missing {name} in {dump}')
    return int(value[1],16)


def receive(fd, deadline, channel):
    duration = deadline - time.monotonic()
    if duration <= 0 or not select.select([fd], [], [], duration)[0]:
        raise TimeoutError(f'timeout on {channel}')
    data = os.read(fd, 4096)
    if not data:
        raise RuntimeError(f'{channel} closed')
    return data


def expect_serial(fd, transcript, expected):
    received = bytearray()
    deadline = time.monotonic() + 12
    while not received.endswith(expected):
        if len(received) > 8192:
            raise RuntimeError(f'Expected {expected!r}; received {bytes(received)!r}')
        chunk = receive(fd, deadline, 'serial')
        received.extend(chunk)
        transcript.write(chunk)
        transcript.flush()
    return bytes(received)


def measure_idle(monitor, child, logs, seconds):
    thread = monitor.send('query-cpus-fast')[0]['thread-id']
    stat = Path(f'/proc/{child.pid}/task/{thread}/stat')
    if not stat.is_file():
        return
    def ticks():
        fields = stat.read_text().rsplit(')', 1)[1].split()
        return int(fields[11]) + int(fields[12])
    time.sleep(0.05)
    start_ticks, start = ticks(), time.monotonic()
    time.sleep(seconds)
    elapsed = time.monotonic() - start
    end_ticks = ticks()
    result = {'thread':'QEMU vCPU 0', 'wall_seconds':round(elapsed,6), 'cpu_ticks':end_ticks - start_ticks,
              'clock_ticks_per_second':os.sysconf('SC_CLK_TCK')}
    (logs/'idle.json').write_text(json.dumps(result,indent=2)+'\n')


def boot(exe, firmware, disk, directory, logs, tag, commands, layout, memory_mib, idle_seconds=0):
    pipe_name = directory / ('uart-' + tag)
    input_pipe, output_pipe = Path(str(pipe_name) + '.in'), Path(str(pipe_name) + '.out')
    os.mkfifo(input_pipe, 0o600)
    os.mkfifo(output_pipe, 0o600)
    cmd = board(exe, firmware, disk, memory_mib) + ['-S', '-qmp', 'stdio', '-chardev',
            f'pipe,id=uart,path={pipe_name}', '-serial', 'chardev:uart']
    (logs / (tag + '-argv.json')).write_text(json.dumps(cmd, indent=2) + '\n')
    def report(name, value):
        (logs / (tag + '-' + name + '.txt')).write_text(value)
    with (logs / (tag+'-stderr.txt')).open('wb') as stderr, (logs / (tag+'-serial.txt')).open('wb') as serial:
        tx = os.open(input_pipe, os.O_RDWR | os.O_NONBLOCK)
        rx = os.open(output_pipe, os.O_RDWR | os.O_NONBLOCK)
        try:
            with subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=stderr) as child:
                try:
                    monitor = QMP(child)
                    initial = monitor.registers(); report('reset', initial)
                    if register(initial, 'PC') != 0:
                        raise RuntimeError('CPU did not start at the ROM base')
                    monitor.send('cont')
                    expected = b'Resolute Rust / ARM64\r\narm64> '
                    assert expect_serial(rx, serial, expected) == expected
                    if idle_seconds:
                        measure_idle(monitor, child, logs, idle_seconds)
                    for command, answer in commands:
                        os.write(tx, command + b'\r')
                        expected = command + b'\r\n' + (answer + b'\r\n' if answer is not None else b'') + b'arm64> '
                        assert expect_serial(rx, serial, expected) == expected
                    monitor.send('stop')
                    stopped = monitor.registers(); report('running', stopped)
                    pc, sp = register(stopped, 'PC'), register(stopped, 'SP')
                    assert layout['kernel_offset'] <= pc < layout['kernel_offset'] + layout['kernel_bytes'], hex(pc)
                    assert layout['initial_sp'] - 0x7000 <= sp <= layout['initial_sp'] and sp % 16 == 0, hex(sp)
                    monitor.send('quit')
                    if child.wait(timeout=8) != 0:
                        raise RuntimeError('QEMU exited abnormally')
                finally:
                    if child.poll() is None:
                        child.kill()
                        child.wait()
        finally:
            os.close(tx)
            os.close(rx)



def acceptance(exe, firmware, logs, memory_mib, idle_seconds):
    layout=json.loads(firmware.with_name('layout.json').read_text())
    digest=hashlib.sha256(firmware.read_bytes()).hexdigest()
    assert digest == layout['rom_sha256']
    result_path=logs/'result.json'
    result_path.unlink(missing_ok=True)
    version=subprocess.check_output([exe,'--version'],text=True).splitlines()[0]
    print(version,flush=True)
    (logs/'version.txt').write_text(version+'\nROM SHA-256 '+digest+'\n')
    with tempfile.TemporaryDirectory(prefix='resolute-qemu-') as name:
        work=Path(name)
        disk=work/'notes.raw'; shutil.copyfile(ROOT/'notes.raw',disk)
        before=disk.read_bytes()
        def check(tag, tests, media=disk):
            boot(exe,firmware,media,work,logs,tag,tests,layout,memory_mib,idle_seconds if tag=='first' else 0)
        check('first',[(b'arch',b'aarch64'),(b'mem',f'boot RAM bank: {memory_mib} MiB'.encode()),
              (b'disk',b'private VirtIO block disk ready'),(b'load',b'empty'),(b'save cold-boot',b'saved')])
        saved=disk.read_bytes()
        assert note(saved,1)==(1,b'cold-boot') and saved[:512] == before[:512] and saved[1024:] == before[1024:]
        (logs/'after-save.raw').write_bytes(saved)
        check('second', [(b'load',b'cold-boot'),(b'save replacement',b'saved')])
        updated=disk.read_bytes()
        assert note(updated,2)==(2,b'replacement') and updated[:1024]==saved[:1024] and updated[1536:]==saved[1536:]
        check('newest',[(b'load',b'replacement')]); assert disk.read_bytes()==updated
        damaged=bytearray(updated); damaged[1024+16] ^= 32; disk.write_bytes(damaged)
        check('crc-fallback',[(b'load',b'cold-boot')]); assert disk.read_bytes()==damaged
        foreign=bytes([0x5a])*4096; disk.write_bytes(foreign)
        check('foreign',[(b'disk',b'private VirtIO block disk unavailable'),(b'save x',b'disk I/O failed')])
        assert disk.read_bytes()==foreign
        check('no-disk',[(b'disk',b'private VirtIO block disk unavailable')],None)
        identity = (ROOT/'rootfs/etc/os-release').read_bytes().rstrip(b'\n').replace(b'\n',b'\r\n')
        check('filesystem',[(b'pwd',b'/'),(b'ls',b'etc/\r\nusr/'),(b'cd /etc',None),
            (b'pwd',b'/etc'),(b'ls',b'motd\r\nos-release'),(b'cat os-release',identity),
            (b'cat ../etc/./motd',b'Resolute Rust ARM64\r\nType help for console commands.'),
            (b'ls /etc/motd',b'/etc/motd'),(b'cd os-release',b'not a directory'),
            (b'cat /etc/motd/..',b'not a directory'),(b'ls /missing/../etc',b'path not found'),
            (b'pwd',b'/etc'),(b'cat .',b'is a directory'),(b'cd ../../..',None),(b'pwd',b'/')],None)
    result_path.write_text(json.dumps({'result':'PASS','engine':version,'rom_sha256':digest,'vcpus':1,
        'guest_ram_mib':memory_mib,'separate_cold_boots':7,'cases':['first','second','newest','crc-fallback','foreign','no-disk','filesystem']},indent=2)+'\n')
    print('PASS real QEMU reset, register bounds, serial, cross-process persistence, CRC fallback, foreign media, diskless boot and root directory/file operations',flush=True)


if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--rom',type=Path,default=ROOT/'firmware/resolute-arm64.rom')
    p.add_argument('--logs',type=Path,default=ROOT/'qemu-evidence')
    p.add_argument('--ram',type=int,choices=(8,16,32,64),default=8)
    p.add_argument('--idle-seconds',type=float,default=0,help='measure Linux vCPU thread time after the first prompt')
    args=p.parse_args(); exe=locate_qemu()
    if not hasattr(os,'mkfifo') or not __debug__:
        p.error('Real QEMU acceptance requires POSIX FIFOs and enabled Python assertions')
    args.logs.mkdir(parents=True,exist_ok=True)
    acceptance(exe,args.rom.resolve(),args.logs.resolve(),args.ram,args.idle_seconds)
