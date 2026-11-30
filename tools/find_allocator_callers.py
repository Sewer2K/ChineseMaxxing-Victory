"""The callers of the title's arena allocator at rva 0x56a2a60.

The allocator's int3 at +0x1456a2aee is the allocation-fit assert behind the
trap at +0x247af2d. This finds every `call rel32` that targets it and, for
each, the function it sits in from .pdata - so the allocation whose size is
wrong can be named from the caller's own code rather than from the allocator.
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

TARGET = 0x56A2A60
text = None
for name, va, vs, raw, rs in secs:
    if name == ".text":
        text = (va, raw, rs)
tva, traw, trs = text

callers = []
for i in range(traw, traw + trs - 5):
    if d[i] == 0xE8:
        rel = struct.unpack_from("<i", d, i + 1)[0]
        at = tva + (i - traw)
        if at + 5 + rel == TARGET:
            callers.append(at)
print(f"{len(callers)} rel32 callers of rva {TARGET:#x}")

md = Cs(CS_ARCH_X86, CS_MODE_64)
for at in callers:
    hit = [(b, e, u) for (b, e, u) in entries if b <= at < e]
    if not hit:
        print(f"  call at rva {at:#x}: no .pdata entry")
        continue
    b, e, _ = hit[0]
    off, sec = rva2off(b)
    print(f"\n=== call at rva {at:#x}, inside {b:#x}..{e:#x} (.{sec}) ===")
    # Decode the function from its true entry and print up to the call.
    lo = at
    start = b
    o2, _ = rva2off(start)
    for ins in md.disasm(d[o2 : o2 + 0x300], img + start):
        mark = "   <<<< CALLS THE ALLOCATOR" if ins.address == img + at else ""
        if ins.address >= img + at - 0xA0 or mark:
            print(f"  {ins.address:#x}: {ins.mnemonic:8} {ins.op_str}{mark}")
