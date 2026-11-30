"""Disassemble the call site that computes the garbage 774 TB reservation.

The refused-allocation line now names it: refused_from=+0x1e8649f, which is
the return address of the title's own call into XMemVirtualAlloc. This shows
the instructions around it and, above all, what the size is computed from.
"""
import struct
from pathlib import Path
from capstone import Cs, CS_ARCH_X86, CS_MODE_64

EXE = Path(r"E:\GTA6.Xbox.v1.0.2.1-PersonalDump\game_scarlett_master.exe")
d = EXE.read_bytes()

pe = struct.unpack_from("<I", d, 0x3c)[0]
coff = pe + 4
nsec = struct.unpack_from("<H", d, coff + 2)[0]
osz = struct.unpack_from("<H", d, coff + 16)[0]
opt = coff + 20
img = struct.unpack_from("<Q", d, opt + 24)[0]
secs = []
for i in range(nsec):
    o = opt + osz + i * 40
    name = d[o : o + 8].rstrip(b"\0").decode()
    vs, va, rs, raw = struct.unpack_from("<IIII", d, o + 8)
    secs.append((name, va, vs, raw, rs))


def rva2off(rva):
    for name, va, vs, raw, rs in secs:
        if va <= rva < va + max(vs, rs):
            return raw + (rva - va), name
    raise ValueError(hex(rva))


site = 0x5C5FFB4
off, sec = rva2off(site)
print(f"=== call site rva {site:#x} (.{sec}) ===")
chunk = d[off : off + 80]
md = Cs(CS_ARCH_X86, CS_MODE_64)
for ins in md.disasm(chunk, img + site):
    mark = "   <<<< CALLS XMemVirtualAlloc" if ins.address == img + site else ""
    print(f"  {ins.address:#x}: {ins.mnemonic:8} {ins.op_str}{mark}")



