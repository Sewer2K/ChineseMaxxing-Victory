"""Find RIP-relative references to crash globals in the victory-image DLL."""
import struct
from pathlib import Path
import capstone, numpy as np, pefile

PATH = Path(r"E:\victory\cache\images\victory-image-197327d859defd7b.dll")
TARGETS = {0x1471B6348: "callback?", 0x1471B633A: "flag?", 0x1471B6331: "flag2?"}
pe = pefile.PE(str(PATH))
base = pe.OPTIONAL_HEADER.ImageBase
s = next(s for s in pe.sections if s.Name.rstrip(b"\0") == b".text")
data = np.frombuffer(pe.__data__[s.PointerToRawData:s.PointerToRawData + s.SizeOfRawData], dtype=np.uint8)
text_va = base + s.VirtualAddress
hits = {t: [] for t in TARGETS}
CHUNK = 8_000_000
for mod in range(4):
    for start in range(mod, len(data) - 3, CHUNK):
        idx = np.arange(start, min(start + CHUNK, len(data) - 3), dtype=np.int64)
        b = data[idx[:, None] + np.arange(4)].astype(np.int64)
        disp = (b[:, 0] | (b[:, 1] << 8) | (b[:, 2] << 16) | (b[:, 3] << 24))
        disp = np.where(disp >= (1 << 31), disp - (1 << 32), disp)
        target = text_va + idx + 4 + disp
        for t in TARGETS:
            for p in idx[target == t]:
                hits[t].append(int(p))
print(f"text bytes {len(data)}")
for t, ps in hits.items():
    print(f"\n=== {t:#x} {TARGETS[t]}: {len(ps)} references ===")
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    md.detail = True
    for p in ps[:40]:
        rva = s.VirtualAddress + p
        lo = max(0, p - 16)
        code = bytes(data[lo:p + 16])
        print(f"  rva {rva:#x} file {s.PointerToRawData + p:#x}")
        for insn in md.disasm(code, base + s.VirtualAddress + lo):
            mark = " <<<" if insn.address == base + s.VirtualAddress + p - 4 else ""
            print(f"    {insn.address:#x} {insn.mnemonic:<8} {insn.op_str}{mark}")
