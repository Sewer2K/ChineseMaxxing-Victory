"""Disassemble the crash site in the generated victory-image DLL with Python."""
import bisect, sys
from pathlib import Path
import capstone, pefile

PATH = Path(sys.argv[1] if len(sys.argv) > 1 else r"E:\victory\cache\images\victory-image-197327d859defd7b.dll")
RVAS = [int(x, 0) for x in sys.argv[2:]] or [0x2215c35, 0x2215eca, 0x23cf683]
pe = pefile.PE(str(PATH))
base = pe.OPTIONAL_HEADER.ImageBase
print(f"path {PATH} base {base:#x} sections:")
for s in pe.sections:
    print(f"  {s.Name.rstrip(chr(0).encode()).decode()} va {s.VirtualAddress:#x} raw {s.PointerToRawData:#x} size {s.SizeOfRawData:#x}")
ranges = sorted((f.struct.BeginAddress, f.struct.EndAddress) for f in pe.DIRECTORY_ENTRY_EXCEPTION if f.struct.EndAddress > f.struct.BeginAddress)
starts = [r[0] for r in ranges]
def fn(rva):
    i = bisect.bisect_right(starts, rva) - 1
    return ranges[i] if i >= 0 and ranges[i][0] <= rva < ranges[i][1] else None
def off(rva):
    for s in pe.sections:
        if s.VirtualAddress <= rva < s.VirtualAddress + max(s.Misc_VirtualSize, s.SizeOfRawData):
            return s.PointerToRawData + rva - s.VirtualAddress
    raise ValueError(hex(rva))
md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
md.detail = True
for rva in RVAS:
    fr = fn(rva)
    print(f"\n=== crash rva {rva:#x} image {base+rva:#x} function {fr and (hex(fr[0]),hex(fr[1]))} ===")
    start = max(fr[0] if fr else rva - 128, rva - 96)
    end = min(fr[1] if fr else rva + 128, rva + 160)
    code = pe.__data__[off(start):off(end)]
    for insn in md.disasm(code, base + start):
        mark = "  <<<" if insn.address == base + rva else ""
        print(f"{insn.address:#x}  {insn.bytes.hex():<20} {insn.mnemonic:<8} {insn.op_str}{mark}")
