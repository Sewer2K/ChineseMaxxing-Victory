"""Disassemble the layer's own function at rva 0x1e9fdf, from its real entry.

The run now writes to read-only memory at victory.exe+0x1e9fdf, reached from
the title's callback at +0x1e86853 in the path that just succeeded. The
layer's own image has a .pdata too, so the same technique that found the
title's function entries finds this one.
"""
import struct
from pathlib import Path
from capstone import Cs, CS_ARCH_X86, CS_MODE_64

EXE = Path(r"E:\GTA6.Xbox.v1.0.2.1-PersonalDump\victory.exe")
d = EXE.read_bytes()

pe = struct.unpack_from("<I", d, 0x3c)[0]
assert d[pe : pe + 4] == b"PE\0\0", "not a PE"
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
    print(f".{name:8} va {va:#010x} vs {vs:#010x} raw {raw:#010x} rs {rs:#010x}")

# Debug directory: the exception table (.pdata) is entry 3 (IMAGE_DIRECTORY_ENTRY_EXCEPTION).
data_dir = opt + 112
exc_rva, exc_size = struct.unpack_from("<II", d, data_dir + 3 * 8)
print(f"\n.pdata rva {exc_rva:#x} size {exc_size:#x} ({exc_size // 12} entries)")


def rva2off(rva):
    for name, va, vs, raw, rs in secs:
        if va <= rva < va + max(vs, rs):
            return raw + (rva - va), name
    raise ValueError(hex(rva))


po, _ = rva2off(exc_rva)
entries = []
for i in range(0, exc_size, 12):
    begin, end, unwind = struct.unpack_from("<III", d, po + i)
    if begin == 0 and end == 0:
        continue
    entries.append((begin, end, unwind))

TARGET = 0x1E9FDF
containing = [(b, e, u) for (b, e, u) in entries if b <= TARGET < e]
print(f"functions containing rva {TARGET:#x}: {[(hex(b), hex(e)) for b, e, _ in containing]}")

md = Cs(CS_ARCH_X86, CS_MODE_64)
for begin, end, _ in containing:
    off, sec = rva2off(begin)
    print(f"\n=== function {begin:#x}..{end:#x} (.{sec}) ===")
    for ins in md.disasm(d[off : off + (end - begin)], img + begin):
        mark = ""
        if ins.address == img + TARGET:
            mark = "   <<<< THE FAULTING WRITE"
        print(f"  {ins.address:#x}: {ins.mnemonic:8} {ins.op_str}{mark}")
        if ins.mnemonic == "ret" and ins.address > img + TARGET:
            break