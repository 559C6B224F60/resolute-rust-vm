#!/usr/bin/env python3
"""Check the deployed AArch64 MMIO accessors and executable-page cache sequence."""
import argparse
import hashlib
from pathlib import Path
import re
import subprocess


HEADER = re.compile(r"^[0-9a-f]+ <(.+)>:$")
INSN = re.compile(r"^\s*([0-9a-f]+):\s+(.+?)(?:\s*//.*)?$")
ACCESS = re.compile(r"^(ldrb|ldrh|ldr|strb|strh|str) ([wx]\d+), \[x\d+\]$")
ACCESSOR = re.compile(r"::hal::(rd|wr)(8|16|32|64)$|::io_mem::(read|write)_once::<[ui](8|16|32|64)>$")


def audit(objdump, variant, elf, require_pan=False):
    symbols = {}
    registers = []
    pan_setup = []
    current = None
    command = [objdump, "-d", "--demangle", "--no-show-raw-insn", elf]
    with subprocess.Popen(command, stdout=subprocess.PIPE, text=True) as proc:
        for line in proc.stdout:
            header = HEADER.fullmatch(line.rstrip())
            if header:
                current = header[1]
                continue
            insn = INSN.fullmatch(line.rstrip())
            if not insn:
                continue
            code = " ".join(insn[2].lower().split())
            if current and (ACCESSOR.search(current) or "sync_user_icache" in current
                            or current.endswith("::sync_user_code")
                            or current in {"memcpy_load", "memcpy_store"}):
                symbols.setdefault(current, []).append((insn[1], code))
            if current == "die_exception_level":
                pan_setup.append((insn[1], code))
            if any(r in code for r in ("cntv_ctl_el0", "cntv_cval_el0", "cntv_tval_el0",
                                       "cntvct_el0", "cpacr_el1", "cntp_ctl_el0",
                                       "cntp_cval_el0", "cntp_tval_el0")):
                registers.append((insn[1], code))
        if proc.wait():
            raise SystemExit(f"llvm-objdump failed for {elf}")

    widths = set()
    for name, instructions in symbols.items():
        accessor = ACCESSOR.search(name)
        if accessor or name.startswith("memcpy_"):
            accesses = [(pc, code) for pc, code in instructions if code.startswith(("ld", "st"))]
            assert len(accesses) == 1, (name, accesses)
            pc, code = accesses[0]
            match = ACCESS.fullmatch(code)
            assert match, (name, pc, code)
            if accessor:
                direction, width = (accessor[1] or accessor[3], int(accessor[2] or accessor[4]))
                prefix = "ldr" if direction in {"rd", "read"} else "str"
                assert match[1] == prefix + {8: "b", 16: "h", 32: "", 64: ""}[width], (name, code)
                assert match[2][0] == ("x" if width == 64 else "w"), (name, code)
                widths.add((prefix, width))
            print(f"{variant}\t{name}\t{pc}\t{code}")

    assert {("ldr", 32), ("str", 32)} <= widths, (variant, widths)
    if variant == "compat":
        assert {"memcpy_load", "memcpy_store"} <= symbols.keys()
        assert any("cntv_ctl_el0" in code for _, code in registers)
        assert any(re.search(r"cntv_(cval|tval)_el0", code) for _, code in registers)
    if variant == "compat" and require_pan:
        expected = [
            r"mrs x5, id_aa64mmfr1_el1", r"ubfx x5, x5, #(?:20|0x14), #(?:4|0x4)",
            r"cbz x5, 0x([a-f0-9]+).*", r"orr x4, x4, #0x800000",
            r"msr pan, #(?:0|0x0)", r"msr sctlr_el1, x4", r"isb",
        ]
        start = next(i for i, (_, code) in enumerate(pan_setup) if re.fullmatch(expected[0], code))
        block = pan_setup[start:start + len(expected)]
        matches = [re.fullmatch(pattern, code) for pattern, (_, code) in zip(expected, block, strict=True)]
        assert all(matches), block
        assert int(matches[2][1], 16) == int(block[5][0], 16), block
        for pc, code in block:
            print(f"{variant}\tFEAT_PAN boot\t{pc}\t{code}")
    assert any("cpacr_el1" in code for _, code in registers)
    assert any("cntvct_el0" in code for _, code in registers)
    assert all("cntp_" not in code for _, code in registers)
    for pc, code in registers:
        print(f"{variant}\tsystem register\t{pc}\t{code}")

    sequence = [r"mrs .*ctr_el0", r"dc cvau, x\d+", r"dsb ish", r"ic ialluis", r"dsb ish", r"isb"]
    name = next(n for n in symbols if "sync_user_icache" in n or n.endswith("::sync_user_code"))
    offset = 0
    for pc, code in symbols[name]:
        if re.fullmatch(sequence[offset], code):
            print(f"{variant}\t{name}\t{pc}\t{code}")
            offset += 1
            if offset == len(sequence):
                break
    assert offset == len(sequence), name
    print(f"{variant}\tSHA-256\t-\t{hashlib.sha256(elf.read_bytes()).hexdigest()}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--objdump", default="llvm-objdump")
    parser.add_argument("--require-pan", action="store_true", help="check the guarded Asterinas FEAT_PAN boot sequence")
    parser.add_argument("pure", type=Path)
    parser.add_argument("compat", type=Path)
    args = parser.parse_args()
    print("variant\tsymbol\taddress\tinstruction or hash")
    audit(args.objdump, "pure", args.pure)
    audit(args.objdump, "compat", args.compat, args.require_pan)


if __name__ == "__main__":
    main()
