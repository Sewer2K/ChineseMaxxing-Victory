"""Map addresses in the generated victory-image DLL to Rust symbols via its PDB."""
import ctypes
from ctypes import wintypes

DLL = r"E:\victory\cache\images\victory-image-197327d859defd7b.dll"
PDB = r"E:\VIctory-NVIDIA-main\target\release\deps\victory.pdb"
BASE = 0x140000000
ADDRS = [0x142215C35, 0x142215ECA, 0x14221620C, 0x142215A60, 0x142215FD0]

dbg = ctypes.WinDLL("DbgHelp.dll")

class SYMBOL_INFO(ctypes.Structure):
    _fields_ = [
        ("SizeOfStruct", wintypes.ULONG),
        ("TypeIndex", wintypes.ULONG),
        ("Reserved", ctypes.c_uint64 * 2),
        ("Index", wintypes.ULONG),
        ("Size", wintypes.ULONG),
        ("ModBase", ctypes.c_uint64),
        ("Flags", wintypes.ULONG),
        ("Value", ctypes.c_uint64),
        ("Address", ctypes.c_uint64),
        ("Register", wintypes.ULONG),
        ("Scope", wintypes.ULONG),
        ("Tag", wintypes.ULONG),
        ("NameLen", wintypes.ULONG),
        ("MaxNameLen", wintypes.ULONG),
        ("Name", ctypes.c_char * 4096),
    ]

class IMAGEHLP_LINE64(ctypes.Structure):
    _fields_ = [
        ("SizeOfStruct", wintypes.DWORD),
        ("Key", ctypes.c_void_p),
        ("LineNumber", wintypes.DWORD),
        ("FileName", wintypes.LPCWSTR),
        ("Address", ctypes.c_uint64),
    ]

dbg.SymInitialize.argtypes = [wintypes.HANDLE, ctypes.c_char_p, wintypes.BOOL]
dbg.SymLoadModuleEx.argtypes = [wintypes.HANDLE, wintypes.HANDLE, ctypes.c_char_p, ctypes.c_char_p,
                                ctypes.c_uint64, wintypes.DWORD, ctypes.c_void_p, wintypes.DWORD]
dbg.SymFromAddr.argtypes = [wintypes.HANDLE, ctypes.c_uint64, ctypes.POINTER(ctypes.c_uint64), ctypes.POINTER(SYMBOL_INFO)]
dbg.SymGetLineFromAddr64.argtypes = [wintypes.HANDLE, ctypes.c_uint64, ctypes.POINTER(wintypes.DWORD), ctypes.POINTER(IMAGEHLP_LINE64)]

h = wintypes.HANDLE(0xFFFFFFFFFFFFFFFF)
dbg.SymInitialize(h, None, False)
mod = dbg.SymLoadModuleEx(h, None, DLL.encode(), PDB.encode(), BASE, 0, None, 0)
print(f"module {mod:#x}")
for a in ADDRS:
    sym = SYMBOL_INFO()
    sym.SizeOfStruct = ctypes.sizeof(SYMBOL_INFO) - 4096 + 1
    sym.MaxNameLen = 4096
    disp = ctypes.c_uint64()
    ok = dbg.SymFromAddr(h, a, ctypes.byref(disp), ctypes.byref(sym))
    line = IMAGEHLP_LINE64()
    line.SizeOfStruct = ctypes.sizeof(IMAGEHLP_LINE64)
    ln = wintypes.DWORD()
    lok = dbg.SymGetLineFromAddr64(h, a, ctypes.byref(ln), ctypes.byref(line))
    print(f"{a:#x}: ok={ok} name={sym.Name.decode(errors='replace') if ok else '?'} +{disp.value:#x}")
    if lok:
        print(f"    {line.FileName}:{ln.value}")
