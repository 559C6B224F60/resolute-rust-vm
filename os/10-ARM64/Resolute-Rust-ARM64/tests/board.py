"""Deliberately partial peripherals for the instruction-level regression, not QEMU."""
from collections import deque
from pathlib import Path
import os
import struct
import zlib

RAM = 0x40000000
UART = 0x09000000
VIRTIO = 0x0A000000
SLOT = VIRTIO + 31 * 0x200
TAG = b'RSLTARM64NOTEv1\0'


def fdt(size_mib):
    def words(*v):
        return struct.pack('>' + 'I' * len(v), *v)

    def pad(data):
        return data + bytes(-len(data) % 4)

    names = b'#address-cells\0#size-cells\0reg\0'
    def prop(name, *values):
        return words(3, 4 * len(values), names.index(name + b'\0'), *values)

    tree = words(1) + pad(b'\0') + prop(b'#address-cells', 2) + prop(b'#size-cells', 2)
    tree += words(1) + pad(b'memory@40000000\0') + prop(b'reg', 0, RAM, 0, size_mib << 20) + words(2, 2, 9)
    return words(0xd00dfeed, 56 + len(tree) + len(names), 56, 56 + len(tree),
                 40, 17, 16, 0, len(names), len(tree)) + bytes(16) + tree + names


def note(raw, sector):
    data = raw[sector * 512: (sector + 1) * 512]
    magic, sequence, size, crc = struct.unpack_from('<4sIII', data)
    assert magic == b'NOTE' and size <= 120, 'invalid record header'
    payload = data[16:16 + size]
    assert zlib.crc32(data[4:12] + payload) == crc, 'record CRC mismatch'
    return sequence, payload


class InputConsumed(Exception):
    pass


class Board:
    def __init__(self, rom, commands, disk, mib=32, read_only=False, dtb=None):
        self.rom = rom
        self.ram = bytearray(mib << 20)
        dtb = fdt(mib) if dtb is None else dtb
        self.ram[:len(dtb)] = dtb
        self.input = deque(commands)
        self.output = bytearray()
        self.uart_control = 0
        self.disk = disk
        self.read_only = read_only
        self.regs = {0x34: 8}
        self.consumed = 0
        self.requests = []
        self.min_stack = None

    def region(self, address, size):
        offset = address - RAM
        if not (0 <= offset <= len(self.ram) - size):
            raise ValueError(f'invalid RAM access at {address:#x}, size {size}')
        return offset

    def ram_read(self, address, size):
        start = self.region(address, size)
        return int.from_bytes(self.ram[start:start + size], 'little')

    def ram_write(self, address, size, value):
        start = self.region(address, size)
        self.ram[start:start + size] = (value & ((1 << (8 * size)) - 1)).to_bytes(size, 'little')

    def read(self, address, size):
        if RAM <= address:
            return self.ram_read(address, size)
        if 0 <= address <= len(self.rom) - size:
            return int.from_bytes(self.rom[address:address + size], 'little')
        if address == UART + 0x18 and size == 4:
            return 0
        if address == UART and size == 4:
            assert self.uart_control & 0x201 == 0x201
            if not self.input:
                raise InputConsumed
            return self.input.popleft()
        if VIRTIO <= address < VIRTIO + 32 * 0x200 and size == 4:
            if self.disk is None or address < SLOT:
                return 0
            offset = address - SLOT
            if offset == 0x10:
                return (512 | (32 if self.read_only else 0)) if self.regs.get(0x14, 0) == 0 else 1
            values = {0: 0x74726976, 4: 2, 8: 2, 0x100: self.disk.stat().st_size // 512, 0x104: 0}
            return values.get(offset, self.regs.get(offset, 0))
        raise ValueError(f'unmodelled read {size}@{address:#x}')

    def write(self, address, size, value):
        if RAM <= address:
            self.ram_write(address, size, value)
            return
        if address in (0x08000421, 0x08000821, 0x08000104, 0x08010004, 0x08010000, 0x08000000):
            return  # interrupt delivery and the WFI wakeup are covered in real QEMU
        if UART <= address < UART + 0x80 and size == 4:
            if address == UART:
                assert self.uart_control & 0x101 == 0x101
                self.output.append(value & 255)
            elif address == UART + 0x30:
                self.uart_control = value
            return
        if self.disk is not None and SLOT <= address < SLOT + 0x200 and size == 4:
            offset = address - SLOT
            if offset == 0x50:
                assert value == 0
                self.notify()
            elif offset == 0x64:
                self.regs[0x60] &= ~value
            else:
                self.regs[offset] = value
            return
        raise ValueError(f'unmodelled write {size}@{address:#x}')

    def notify(self):
        assert self.regs[0x70] == 15 and self.regs[0x44] == 1 and self.regs[0x38] == 8
        desc, avail, used = (self.regs[lo] | self.regs[lo + 4] << 32 for lo in (0x80, 0x90, 0xa0))
        next_index = (self.consumed + 1) & 0xffff
        assert self.ram_read(avail + 2, 2) == next_index and self.ram_read(used + 2, 2) == self.consumed
        index = self.consumed % 8
        head = self.ram_read(avail + 4 + index * 2, 2)

        def descriptor(slot):
            assert 0 <= slot < 8
            return struct.unpack_from('<QIHH', self.ram, self.region(desc + 16 * slot, 16))

        header, length, flags, follow = descriptor(head)
        assert length == 16 and flags == 1
        op, reserved, sector = struct.unpack_from('<IIQ', self.ram, self.region(header, 16))
        assert reserved == 0
        result_length = 1
        if op in (0, 1):
            address, length, flags, follow = descriptor(follow)
            assert length == 512 and flags == (3 if op == 0 else 1) and sector < self.disk.stat().st_size // 512
            start = self.region(address, length)
            with self.disk.open('rb' if op == 0 else 'r+b') as backing:
                backing.seek(512 * sector)
                if op == 0:
                    data = backing.read(512)
                    assert len(data) == 512
                    self.ram[start:start + 512] = data
                    result_length += 512
                else:
                    assert not self.read_only and sector in (1, 2)
                    backing.write(self.ram[start:start + 512])
        elif op == 4:
            assert sector == 0
            with self.disk.open('r+b') as backing:
                os.fsync(backing.fileno())
        else:
            raise ValueError(f'unsupported disk operation {op}')
        status, length, flags, _ = descriptor(follow)
        assert length == 1 and flags == 2
        self.ram_write(status, 1, 0)
        self.ram_write(used + 4 + index * 8, 4, head)
        self.ram_write(used + 8 + index * 8, 4, result_length)
        self.ram_write(used + 2, 2, next_index)
        self.regs[0x60] = 1
        self.consumed = next_index
        self.requests.append((op, sector))
