"""Disassemble the guard at title rva 0x1cf336c and its caller chain.

The run stops on 0x80000003 at +0x1cf336c, from the title's +0x5cabb41.
This shows what the guard calls, so the vtable offset it goes through names
the next slot the engine has to answer.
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
psize = 0x0036CBAC
entries = []
for i in range(0, psize, 12):
    begin, end, unwind = struct.unpack_from("<III", d, po + i)
    if begin or end:
        entries.append((begin, end, unwind))

md = Cs(CS_ARCH_X86, CS_MODE_64)
for target in (0x1CF336C, 0x5CABB41):
    hit = [(b, e, u) for (b, e, u) in entries if b <= target < e]
    print(f"=== title rva {target:#x}: {[(hex(b), hex(e)) for b, e, _ in hit]} ===")
    for begin, end, _ in hit:
        off, sec = rva2off(begin)
        lo = max(begin, target - 0x120)
        o2, _ = rva2off(lo)
        for ins in md.disasm(d[o2 : o2 + (target + 12 - lo)], img + lo):
            mark = "   <<<< THIS FRAME" if ins.address == img + target else ""
            print(f"  {ins.address:#x}: {ins.mnemonic:8} {ins.op_str}{mark}")
    print()