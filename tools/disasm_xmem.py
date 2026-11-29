import pefile, capstone, struct, sys

PATH = r'E:\GTA6.Xbox.v1.0.2.1-PersonalDump\game_scarlett_master.exe'
pe = pefile.PE(PATH)
base = pe.OPTIONAL_HEADER.ImageBase
text = next(s for s in pe.sections if s.Name.rstrip(b'\0') == b'.text')
va, raw, size = text.VirtualAddress, text.PointerToRawData, text.SizeOfRawData
data = pe.__data__[raw:raw+size]
pdata = sorted((f.struct.BeginAddress, f.struct.EndAddress) for f in pe.DIRECTORY_ENTRY_EXCEPTION)

def function_at(rva):
    lo, hi = 0, len(pdata)
    while lo < hi:
        mid = (lo + hi) // 2
        if pdata[mid][0] <= rva: lo = mid + 1
        else: hi = mid
    if lo and pdata[lo-1][0] <= rva < pdata[lo-1][1]: return pdata[lo-1]
    return None

def read(rva, n):
    off = rva - va
    return data[off:off+n]

md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
md.detail = True
wanted = [int(x, 0) for x in sys.argv[1:]] or [0x1e1d00a,0x1e1d039,0x1e1d181,0x1e1d288,0x1e1d369,0x1e1d4d6,0x1e8649a,0x1e8659e,0x1e865d0,0x1e86600,0x1e86630,0x1e8666c,0x1e6c1a6,0x1e6c1cb,0x1e6c273,0x1e6c451,0x24786b9,0x193e220,0x22163ad,0x2216008,0x2216042,0x247454e]
for rva in wanted:
    fn = function_at(rva)
    print(f'\n===== call {rva:#x} in function {fn and tuple(hex(x) for x in fn)} =====')
    start = rva - 72
    for insn in md.disasm(read(start, 104), base + start):
        mark = ' <== XMemVirtualAlloc' if insn.address == base + rva else ''
        print(f'{insn.address:#x}  {insn.mnemonic:8} {insn.op_str}{mark}')
