"""Verify documented title patch offsets against the current executable.

Prints image bytes and disassembly at each candidate. Read-only.
"""
from pathlib import Path
import capstone, pefile

PATH = Path(r"E:\GTA6.Xbox.v1.0.2.1-PersonalDump\game_scarlett_master.exe")
OUT = Path(r"E:\victory\analysis\memory-project\offset-verification.txt")
pe = pefile.PE(str(PATH))
base = pe.OPTIONAL_HEADER.ImageBase
md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
md.detail = True

# (name, rva, length, expected byte snippets from ReVIctoryN docs)
candidates = [
    ("stream ring init", 0x28cb7d0, 0xd0, "mov ecx,80h at +0x28cb7e7; cmp cl,10h at +0x28cb865"),
    ("tex job list caps", 0x3bdd9b0, 0x40, "mov r9d,400h; mov edx,200h; mov r8d,80h"),
    ("tex level pool limit", 0x2479690, 0x60, "mov r11,185c00000h + Series S cmov"),
    ("ring in-flight budget", 0x4f2a440, 0x80, "cmp rdx,20000000h at +0x4f2a483"),
    ("job pool configs", 0x6188d28, 0x60, "data: worker counts 8,5,1,1"),
]

def rva_to_off(rva):
    for s in pe.sections:
        if s.VirtualAddress <= rva < s.VirtualAddress + max(s.Misc_VirtualSize, s.SizeOfRawData):
            return s.PointerToRawData + (rva - s.VirtualAddress)
    raise ValueError(hex(rva))

lines = [f"artifact {PATH}", f"image base {base:#x}"]
for name, rva, length, expected in candidates:
    off = rva_to_off(rva)
    raw = pe.__data__[off:off + length]
    lines += ["", f"=== {name} rva {rva:#x} file offset {off:#x} ===", f"expected: {expected}",
              f"bytes: {raw[:64].hex()}"]
    # Align disassembly start at a few bytes before to capture the whole instruction.
    start = rva - 8
    soff = rva_to_off(start)
    code = pe.__data__[soff:soff + length + 8]
    for insn in md.disasm(code, base + start):
        if not (rva - 16 <= insn.address - base <= rva + length):
            continue
        lines.append(f"{insn.address:#x}  {insn.bytes.hex():<20} {insn.mnemonic:<8} {insn.op_str}")
OUT.write_text("\n".join(lines), encoding="utf-8")
print(f"wrote {OUT} ({len(lines)} lines)")
