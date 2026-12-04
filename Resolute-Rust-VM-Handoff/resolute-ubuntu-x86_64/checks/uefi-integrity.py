"""Verify the ESP and reject an unreadable kernel on a disposable QEMU overlay."""
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile

import pexpect

BASE = Path(__file__).resolve().parents[1]

def u16(data, at):
    return struct.unpack_from("<H", data, at)[0]

def u32(data, at):
    return struct.unpack_from("<I", data, at)[0]

class Esp:
    def __init__(self, data):
        self.data = data
        self.sector = u16(data, 11)
        self.cluster = self.sector * data[13]
        self.fat = self.sector * u16(data, 14)
        self.data_start = self.fat + self.sector * data[16] * u32(data, 36)
        self.root = u32(data, 44)

    def offset(self, cluster):
        return self.data_start + (cluster - 2) * self.cluster

    def chain(self, cluster):
        count = (len(self.data) - self.data_start) // self.cluster
        for _ in range(count):
            if 0x0ffffff8 <= cluster <= 0x0fffffff:
                return
            assert 2 <= cluster < count + 2
            start = self.offset(cluster)
            yield self.data[start:start + self.cluster]
            cluster = u32(self.data, self.fat + cluster * 4) & 0x0fffffff
        raise ValueError("FAT chain loop")

    def lookup(self, directory, name):
        for cluster in self.chain(directory):
            for position in range(0, len(cluster), 32):
                entry = cluster[position:position + 32]
                if entry[:11] == name:
                    return (u16(entry, 20) << 16) | u16(entry, 26), u32(entry, 28)
        raise ValueError(f"Missing {name!r}")

def main():
    expected_path = Path(sys.argv[1]) if len(sys.argv) > 1 else BASE/"firmware/BOOTX64.EFI"
    expected = expected_path.read_bytes()
    disk = BASE/"resolute-rust.qcow2"
    with tempfile.TemporaryDirectory(prefix="resolute-efi-qa-") as temp:
        folder = Path(temp)
        for name in ("start-linux.sh","firmware"):
            (folder/name).symlink_to(BASE/name)
        image = folder/disk.name
        esp_file = folder/"esp.raw"
        mib = 1024*1024
        subprocess.run(["qemu-img","dd","-f","qcow2","-O","raw",f"if={disk}",f"of={esp_file}","bs=1M","skip=1","count=64"],check=True)
        esp = Esp(esp_file.read_bytes())
        efi, _ = esp.lookup(esp.root, b"EFI        ")
        boot, _ = esp.lookup(efi, b"BOOT       ")
        loader, size = esp.lookup(boot, b"BOOTX64 EFI")
        assert size == len(expected)
        assert b"".join(esp.chain(loader))[:size] == expected
        cluster, _ = esp.lookup(esp.root, b"KERNEL     ")
        first = esp.offset(cluster)
        assert first % 512 == 0 and esp.data[first:first + 4] == b"\x7fELF"
        block = folder/"bad-sector"
        block.write_bytes(b"BAD!" + esp.data[first + 4:first + 512])
        subprocess.run(["qemu-img","create","-q","-f","qcow2","-F","qcow2","-b",disk,image],check=True)
        subprocess.run(["qemu-io","-f","qcow2","-c",f"write -q -s {block} {mib + first} 512",image],check=True)
        env = dict(os.environ,VM_BOOT="uefi",VM_RAM="96",VM_ACCEL="tcg",VM_NET="off")
        vm = pexpect.spawn("sh", ["start-linux.sh"], cwd=temp, env=env, encoding="utf-8", codec_errors="replace", timeout=30)
        try:
            wanted = "Resolute Rust UEFI: load error 0x8000000000000003"
            assert vm.expect_exact([wanted,"Resolute Rust UEFI: entering kernel",pexpect.EOF]) == 0, vm.before
            print("PASS EFI loader read back exactly; the loader rejected the corrupted ELF before kernel handoff.")
        finally:
            vm.close(force=True)

if __name__ == "__main__":
    main()
