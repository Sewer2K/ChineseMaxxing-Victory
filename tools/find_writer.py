"""The writer of the title global at rva 0x75e6ff0, from its real .pdata entry.

The 2 MiB bound at +0x247af2d adds a global to a pair the title wrote itself
(0 and a fixed 64 or 85 MiB), so the global has to be about -64 MiB for the
bound to hold. rva 0x75e6ff0 is twelve bytes before the global that the
caller zeroes at +0x14248d944, which makes it a size that has been released.

The earlier reference scan was brute force and produced misaligned listings.
This instead finds the function containing each candidate offset from .pdata
and decodes it from its true entry, so the instruction that writes the global
is read rather than guessed at.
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

GLOBAL = 0x75E6FF0
print(f"the global's rva: {GLOBAL:#x}")

text = None
for name, va, vs, raw, rs in secs:
    if name == ".text":
        text = (va, raw, rs)
tva, traw, trs = text

# Collect candidate offsets whose rip-relative displacement resolves to the
# global for some plausible instruction length, then keep only the ones that
# sit inside a real function per .pdata.
candidates = {}
for i in range(traw, traw + trs - 8):
    disp = struct.unpack_from("<i", d, i)[0]
    for tail in (4, 7, 3, 6, 8, 5):
        target = tva + (i - traw) + tail + disp
        if target == GLOBAL:
            at = tva + (i - traw)
            if at not in candidates:
                candidates[at] = tail
            break
print(f"{len(candidates)} candidate offsets")

md = Cs(CS_ARCH_X86, CS_MODE_64)
for at, tail in sorted(candidates.items()):
    hit = [(b, e, u) for (b, e, u) in entries if b <= at < e]
    if not hit:
        print(f"  rva {at:#x}: no .pdata entry (not an instruction start)")
        continue
    b, e, _ = hit[0]
    off, sec = rva2off(b)
    found = None
    for ins in md.disasm(d[off : off + (at - b) + 16], img + b):
        if ins.address == img + at:
            found = ins
            break
    if found is None:
        print(f"  rva {at:#x}: inside {b:#x}..{e:#x} but not decodable")
        continue
    print(f"\n  rva {at:#x} in {b:#x}..{e:#x} (.{sec})")
    print(f"    {found.mnemonic} {found.op_str}")
    # Show the function around it: the write and what follows.
    lo = max(b, at - 0x60)
    o2, _ = rva2off(lo)
    for ins in md.disasm(d[o2 : o2 + (at + 24 - lo)], img + lo):
        mark = "   <<<< THIS" if ins.address == img + at else ""
        print(f"      {ins.address:#x}: {ins.mnemonic:8} {ins.op_str}{mark}")