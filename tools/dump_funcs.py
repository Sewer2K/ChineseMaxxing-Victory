"""Dump full disassembly of selected functions from the PE exception table.
Usage: python dump_funcs.py OUT.txt 0x1e1cf60 0x1e6c110 ...
"""
import sys
from pathlib import Path
import capstone, pefile

PE = r"E:\GTA6.Xbox.v1.0.2.1-PersonalDump\game_scarlett_master.exe"
pe = pefile.PE(PE)
base = pe.OPTIONAL_HEADER.ImageBase
text = next(s for s in pe.sections if s.Name.rstrip(b'\0') == b'.text')
va, raw, size = text.VirtualAddress, text.PointerToRawData, text.SizeOfRawData
data = pe.__data__[raw:raw+size]
ranges = sorted((f.struct.BeginAddress, f.struct.EndAddress)
                for f in pe.DIRECTORY_ENTRY_EXCEPTION if f.struct.EndAddress > f.struct.BeginAddress)
starts = [r[0] for r in ranges]
import bisect
def fn_range(rva):
    i = bisect.bisect_right(starts, rva) - 1
    return ranges[i] if i >= 0 and ranges[i][0] <= rva < ranges[i][1] else None
md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
md.detail = True
out = Path(sys.argv[1])
lines = []
for arg in sys.argv[2:]:
    rva = int(arg, 0)
    fr = fn_range(rva)
    if not fr:
        lines.append(f"# no function range at {rva:#x}")
        continue
    lo, hi = fr
    lines.append(f"\n===== {rva:#x} function {lo:#x}..{hi:#x} ({hi-lo} bytes) =====")
    code = data[lo-va:hi-va]
    for insn in md.disasm(code, base+lo):
        lines.append(f"{insn.address:#x}  {insn.bytes.hex():<20} {insn.mnemonic:<8} {insn.op_str}")
out.write_text("\n".join(lines), encoding="utf-8")
print(f"wrote {out} ({len(lines)} lines)")
