"""Find the call sites of the function that makes the garbage reservation.

refused_from=+0x1e8649f names the XMemVirtualAlloc call inside the function
at 0x141e86440, whose size is a sum of the arguments its caller gave it. This
lists every `call rel32` in .text that targets that function, so the chain
back to where the garbage value is read can be walked one hop at a time.
"""
import struct
from pathlib import Path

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


targets = {
    0x1E86440: "the function that reserves the garbage",
    0x1E86400: "the function before it (calls CreateCommittedResource)",
}
for target, label in targets.items():
    print(f"=== callers of rva {target:#x} ({label}) ===")
    found = []
    for name, va, vs, raw, rs in secs:
        if name != ".text":
            continue
        start_off = raw
        end_off = raw + rs
        i = start_off
        while i < end_off - 5:
            if d[i] == 0xE8:  # call rel32
                rel = struct.unpack_from("<i", d, i + 1)[0]
                dest_rva = va + (i - raw) + 5 + rel
                if dest_rva == target:
                    found.append(va + (i - raw))
            i += 1
    for f in found:
        print(f"  call at rva {f:#x}  (VA {img + f:#x})")
    if not found:
        print("  none by rel32 (reached indirectly)")
    print()