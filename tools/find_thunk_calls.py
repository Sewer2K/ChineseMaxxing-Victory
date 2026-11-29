import pefile, struct, collections

PATH = r'E:\GTA6.Xbox.v1.0.2.1-PersonalDump\game_scarlett_master.exe'
THUNKS = {
    0x5f3fcc0: 'XMemVirtualAlloc',
    0x5f3fcd0: 'XMemAllocatePhysicalPages',
    0x5f3fce0: 'XMemMapPhysicalPages',
    0x5f3fcf0: 'XMemGetWorkingSetStatistics',
    0x5f3fd00: 'XMemIsToolsMemAvailable',
    0x5f3fd10: 'XMemFreePhysicalPages',
    0x5f3fd20: 'XMemMapPhysicalPagesScatter',
    0x5f3fd40: 'XMemAllocDefault',
    0x5f3fd50: 'XMemFreeDefault',
    0x5f3fd70: 'XMemTransferMemory',
    0x5f3fd90: 'XMemAlloc',
    0x5f3fda0: 'XMemFree',
}
pe = pefile.PE(PATH)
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

hits = []
for i in range(len(data)-5):
    if data[i] == 0xe8:
        target = va + i + 5 + struct.unpack_from('<i', data, i+1)[0]
        if target in THUNKS:
            rva = va + i
            hits.append((rva, THUNKS[target], function_at(rva)))
print(f'{len(hits)} calls to xmem thunks')
for name, n in collections.Counter(h[1] for h in hits).most_common():
    print(f'{n:5} {name}')
for wanted in ['XMemVirtualAlloc', 'XMemGetWorkingSetStatistics']:
    print(f'\n{wanted} callers:')
    by_func = collections.defaultdict(list)
    for rva, name, fn in hits:
        if name == wanted: by_func[fn].append(rva)
    for fn, sites in sorted(by_func.items(), key=lambda kv: -len(kv[1])):
        print(f'  {fn}: {len(sites)} calls: ' + ', '.join(hex(s) for s in sites))
