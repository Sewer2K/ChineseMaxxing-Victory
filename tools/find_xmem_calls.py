import pefile, struct, collections

PATH = r'E:\GTA6.Xbox.v1.0.2.1-PersonalDump\game_scarlett_master.exe'
IATS = {
    0x6793a00: 'XMemAlloc',
    0x6793a08: 'XMemAllocDefault',
    0x6793a10: 'XMemAllocatePhysicalPages',
    0x6793a18: 'XMemFree',
    0x6793a20: 'XMemFreeDefault',
    0x6793a28: 'XMemFreePhysicalPages',
    0x6793a30: 'XMemGetWorkingSetStatistics',
    0x6793a38: 'XMemIsToolsMemAvailable',
    0x6793a40: 'XMemMapPhysicalPages',
    0x6793a48: 'XMemMapPhysicalPagesScatter',
    0x6793a50: 'XMemTransferMemory',
    0x6793a58: 'XMemVirtualAlloc',
    0x6793a68: 'VirtualAlloc',
    0x6793a70: 'VirtualFree',
}
pe = pefile.PE(PATH)
text = next(s for s in pe.sections if s.Name.rstrip(b'\0') == b'.text')
va, raw, size = text.VirtualAddress, text.PointerToRawData, text.SizeOfRawData
data = pe.__data__[raw:raw+size]
pdata = []
for f in getattr(pe, 'DIRECTORY_ENTRY_EXCEPTION', []):
    pdata.append((f.struct.BeginAddress, f.struct.EndAddress))
pdata.sort()

def function_at(rva):
    lo, hi = 0, len(pdata)
    while lo < hi:
        mid = (lo + hi) // 2
        if pdata[mid][0] <= rva:
            lo = mid + 1
        else:
            hi = mid
    if lo and pdata[lo-1][0] <= rva < pdata[lo-1][1]:
        return pdata[lo-1]
    return None

hits = []
for i in range(len(data)-6):
    if data[i] == 0xff and data[i+1] in (0x15, 0x25):
        disp = struct.unpack_from('<i', data, i+2)[0]
        target = va + i + 6 + disp
        if target in IATS:
            rva = va + i
            hits.append((rva, IATS[target], function_at(rva)))
print(f'{len(hits)} calls to xmem/memory APIs')
by_name = collections.Counter(h[1] for h in hits)
for name, n in by_name.most_common():
    print(f'{n:5} {name}')
print('\nXMemVirtualAlloc call sites by containing function:')
by_func = collections.defaultdict(list)
for rva, name, fn in hits:
    if name == 'XMemVirtualAlloc':
        by_func[fn].append(rva)
for fn, sites in sorted(by_func.items(), key=lambda kv: -len(kv[1])):
    print(f'  {fn}: {len(sites)} calls: ' + ', '.join(hex(s) for s in sites))
