"""The writer of rva 0x75e6ff0, from real function entries only.

rva 0x56a2a60 is not a function: .pdata shows it inside a data blob
(0x5f3fbb0..0x5f3fbd3), so the 'arena allocator' decoded from it was a
misaligned decode of data bytes. This finds the writer by decoding the
candidate regions as code from their true .pdata function entries.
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
print(f"{len(entries)} functions")

GLOBAL = 0x75E6FF0
text = None
for name, va, vs, raw, rs in secs:
    if name == ".text":
        text = (va, raw, rs)
tva, traw, trs = text

# Every offset whose rip-relative displacement resolves to the global, for a
# plausible instruction length. Then decode only from real function entries.
candidates = {}
for i in range(traw, traw + trs - 8):
    disp = struct.unpack_from("<i", d, i)[0]
    for tail in (4, 7, 3, 6, 8, 5):
        if tva + (i - traw) + tail + disp == GLOBAL:
            candidates[tva + (i - traw)] = tail
            break
print(f"{len(candidates)} candidate offsets")

md = Cs(CS_ARCH_X86, CS_MODE_64)
found = 0
for at, tail in sorted(candidates.items()):
    hit = [(b, e, u) for (b, e, u) in entries if b <= at < e]
    if not hit:
        continue
    b, e, _ = hit[0]
    off, sec = rva2off(b)
    ins_at = None
    for ins in md.disasm(d[off : off + (at - b) + 16], img + b):
        if ins.address == img + at:
            ins_at = ins
            break
    if ins_at is None:
        continue
    found += 1
    print(f"\n=== rva {at:#x} in {b:#x}..{e:#x} (.{sec}) ===")
    print(f"    {ins_at.mnemonic} {ins_at.op_str}")
    lo = max(b, at - 0x50)
    o2, _ = rva2off(lo)
    for ins in md.disasm(d[o2 : o2 + (at + 20 - lo)], img + lo):
        mark = "   <<<< THE WRITE" if ins.address == img + at else ""
        print(f"  {ins.address:#x}: {ins.mnemonic:8} {ins.op_str}{mark}")
print(f"\n{found} decoded from real entries")