"""Disassemble the function that calls the garbage-reservation helper.

refused_from=+0x1e8649f put the reservation inside 0x141e86440, and that
function's only rel32 caller is the `call` at rva 0x145c5ffc1. The window
that call sits in was previously decoded mid-instruction, so this finds a
start offset that decodes cleanly up to it and prints the whole function:
what the four operands of the garbage size (rcx, rdx, r8, r9) are read from
is the value the engine answers differently from victory_gpu.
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


CALLER = 0x5C5FFC1
off, sec = rva2off(CALLER)

md = Cs(CS_ARCH_X86, CS_MODE_64)

# Find a start offset in [CALLER-0x600, CALLER-0x40] whose decode puts an
# instruction boundary exactly on CALLER. That is the function's real entry
# neighbourhood, and it makes the listing readable rather than shifted.
best = None
for back in (0x900, 0x700, 0x500, 0x300):
    start = off - back
    if start < 0:
        break
    hit = False
    for ins in md.disasm(d[start : start + back + 16], img + CALLER - back):
        if ins.address == img + CALLER:
            hit = True
            break
    if hit:
        best = start
        break

if best is None:
    raise SystemExit("no clean start offset found")

span = off - best
print(f"=== function containing the call at rva {CALLER:#x} ===")
print(f"    decoded from rva {CALLER-span:#x}, {span} bytes before the call")
print()
for ins in md.disasm(d[best : off + 0x60], img + CALLER - span):
    mark = ""
    if ins.address == img + CALLER:
        mark = "   <<<< CALLS the reservation helper"
    if ins.mnemonic == "ret" and ins.address > img + CALLER:
        break
    print(f"  {ins.address:#x}: {ins.mnemonic:8} {ins.op_str}{mark}")


