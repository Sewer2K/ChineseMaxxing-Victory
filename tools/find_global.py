"""Find every write to the global the 2 MiB bound adds.

The trap at +0x247af2d checks `[rsp+0x78] - [rsp+0x70] + a global <= 0x1fffff`
where the stack pair is 0 and 64 or 85 MiB, so the global has to be a large
negative number for the check to pass. This finds the instruction that
computes `[rip + 0x516c0cb]`'s address and then every write to it.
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

# The reference: `mov rax, qword ptr [rip + 0x516c0cb]` at rva 0x247af1e,
# 7 bytes long, so rip after it is 0x247af25.
GLOBAL = 0x247AF1E + 7 + 0x516C0CB
print(f"the global's rva: {GLOBAL:#x}")

text = None
for name, va, vs, raw, rs in secs:
    if name == ".text":
        text = (va, raw, rs)
assert text
tva, traw, trs = text

# Every rip-relative reference whose target is the global. The instruction
# length varies, so try each plausible length for the encoded displacement.
hits = []
for i in range(traw, traw + trs - 8):
    disp = struct.unpack_from("<i", d, i)[0]
    for tail in (4, 7, 3, 6, 8, 5):
        target = tva + (i - traw) + tail + disp
        if target == GLOBAL:
            hits.append((tva + (i - traw), f"disp ends +{tail - 4:#x}"))
            break
print(f"{len(hits)} rip-relative references:")
md = Cs(CS_ARCH_X86, CS_MODE_64)
for at, note in hits:
    off = traw + (at - tva)
    # Decode from a point before it to read the instruction.
    for back in range(0, 12):
        chunk = d[off - back : off - back + 24]
        found = None
        for ins in md.disasm(chunk, img + at - back):
            if ins.address == img + at:
                found = ins
                break
        if found:
            print(f"  rva {at:#x}: {found.mnemonic} {found.op_str}   ({note})")
            break