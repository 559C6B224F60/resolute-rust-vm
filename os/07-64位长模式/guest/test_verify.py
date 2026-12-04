"""Host-side smoke tests for the M05 verifier using synthetic observations."""
import struct
import unittest

from verify import verify_memory, verify_registers, verify_trace


def snapshots():
    low = bytearray(422)
    for offset, marker in zip((0, 4, 8), b"TPL"):
        low[offset] = marker
    struct.pack_into(
        "<QQQQHI", low, 0x180, 0, 0x00CF9A000000FFFF, 0x00CF93000000FFFF,
        0x00209B0000000000, 31, 0x680,
    )
    tables = bytearray(20480)
    for offset, entry in (
        (0x0000, 0x11023), (0x1000, 0x12023), (0x1018, 0x13023),
        (0x2000, 0xE3), (0x3FF8, 0x14023),
    ):
        struct.pack_into("<Q", tables, offset, entry)
    for page in range(16):
        struct.pack_into("<Q", tables, 0x4F80 + page * 8, 0xFFFF0001 + page * 4096)
    return low, tables


REGISTERS = (
    "RSP=00000000000077f8 RIP=00000000ffff4004 EFL=00000002 CPL=0 HLT=1\n"
    "CS =0018 0000000000000000 00000000 00209b00 DPL=0 CS64\n"
    "GDT=     0000000000000680 0000001f\n"
    "CR0=e0010011 CR2=00000000 CR3=00010000 CR4=00000020\n"
    "EFER=0000000000000500\n"
)
TRACE = "\n".join(f"0x{address:016x}: op" for address in (
    0xFFFFFFF0, 0xFFFF2000, 0xFFFF3000, 0xFFFF3200, 0xFFFF3F00, 0xFFFF4000,
))


class VerifyTests(unittest.TestCase):
    def test_all_valid_entries(self):
        self.assertIn("checked 2560 entries, 21 present", verify_memory(*snapshots()))

    def test_unexpected_mappings_and_permissions(self):
        for offset, value in (
            (0x1230, 0x15001),  # present in a previously unchecked PDPT slot
            (0x2008, 0x200083),  # additional low 2 MiB page
            (0x3FF8, 0x14063),  # dirty bit on a nonleaf
            (0x4F90, 0xFFFF2003),  # writable high ROM page
            (0x4F90, 0xFFFF2041),  # dirty bit on a read-only page
        ):
            with self.subTest(offset=offset, value=value):
                low, tables = snapshots()
                struct.pack_into("<Q", tables, offset, value)
                with self.assertRaisesRegex(ValueError, "page table entry"):
                    verify_memory(low, tables)

    def test_truncated_ram_and_corrupted_gdt(self):
        low, tables = snapshots()
        with self.assertRaisesRegex(ValueError, "page table dump size"):
            verify_memory(low, tables[:-1])
        low[0x18A] ^= 1
        with self.assertRaisesRegex(ValueError, "GDT descriptors"):
            verify_memory(low, tables)

    def test_register_checks_survive_python_optimization(self):
        self.assertIn("RIP=0x00000000ffff4004", verify_registers(REGISTERS, 8))
        for old, new in (
            ("CR4=00000020", "CR4=00001020"),
            ("EFER=0000000000000500", "EFER=0000000000000100"),
            ("00209b00", "00409b00"),
        ):
            with self.subTest(register=old), self.assertRaises(ValueError):
                verify_registers(REGISTERS.replace(old, new), 8)

    def test_trace_requires_order(self):
        verify_trace(TRACE)
        lines = TRACE.splitlines()
        lines[2], lines[3] = lines[3], lines[2]
        with self.assertRaisesRegex(ValueError, "0xffff3200"):
            verify_trace("\n".join(lines))


if __name__ == "__main__":
    unittest.main()
