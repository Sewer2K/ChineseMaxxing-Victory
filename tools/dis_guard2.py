"""The function that traps on the 2 MiB bound, from its own .pdata entry.

+0x247af2d is `int3` after a check that `[rsp+0x78] - [rsp+0x70] + a global`
is at most 0x1fffff. This decodes the whole function from its entry, so the
two stack values can be traced back to where they are written.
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


po, _ = rva2off(0x0ABCF000)
entries = []
for i in range(0, 0x0036CBAC, 12):
    b, e, u = struct.unpack_from("<III", d, po + i)
    if b or e:
        entries.append((b, e, u))

TARGET = 0x248D92E
hit = [(b, e, u) for (b, e, u) in entries if b <= TARGET < e]
print(f"functions containing rva {TARGET:#x}: {[(hex(b), hex(e)) for b, e, _ in hit]}")
md = Cs(CS_ARCH_X86, CS_MODE_64)
for begin, end, _ in hit:
    off, sec = rva2off(begin)
    print(f"=== function {begin:#x}..{end:#x} (.{sec}) ===")
    for ins in md.disasm(d[off : off + (end - begin)], img + begin):
        mark = ""
        if ins.address == img + TARGET or ins.address == img + 0x248D947:
            mark = "   <<<< CALLED HERE"
        if False:
            mark = "   <<<< THE int3"
        print(f"  {ins.address:#x}: {ins.mnemonic:8} {ins.op_str}{mark}")
