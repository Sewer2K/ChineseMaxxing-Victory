#!/usr/bin/env python3
"""Static index of game_scarlett_master.exe, using pefile + capstone only.

The goal is a repeatable, file-only map of the systems that matter for running
the console build on a PC:

  * PE sections, imports, and function boundaries from the exception table;
  * every direct or IAT call to XMem / D3D12 / file / shader APIs;
  * which function contains each call (and what that function calls);
  * large constants and shader/memory strings, with locations;
  * per-function disassembly for the functions around those calls.

No target is executed and no game file is modified. Outputs go under
E:\\victory\\analysis\\static\\ so nothing is written near the game or on C:.
"""
from __future__ import annotations

import argparse
import bisect
import collections
import hashlib
import json
import os
import re
import struct
import sys
from pathlib import Path

import capstone
import pefile

GAME = Path(r"E:\GTA6.Xbox.v1.0.2.1-PersonalDump\game_scarlett_master.exe")
BACKUP = Path(r"E:\game-backups\game_scarlett_master.exe")
OUT = Path(r"E:\victory\analysis\static")

HEX = lambda n: f"0x{n:x}"


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 22), b""):
            h.update(chunk)
    return h.hexdigest()


class Image:
    def __init__(self, path: Path):
        self.path = path
        self.pe = pefile.PE(str(path), fast_load=False)
        self.base = self.pe.OPTIONAL_HEADER.ImageBase
        self.size = self.path.stat().st_size
        self.data = self.pe.__data__
        self.sections = []
        for s in self.pe.sections:
            self.sections.append({
                "name": s.Name.rstrip(b"\0").decode("ascii", "replace"),
                "va": s.VirtualAddress,
                "rva": s.VirtualAddress,
                "raw": s.PointerToRawData,
                "raw_size": s.SizeOfRawData,
                "virtual_size": s.Misc_VirtualSize,
                "characteristics": s.Characteristics,
            })
        self.text = next(s for s in self.sections if s["name"] == ".text")
        self.text_bytes = self.data[self.text["raw"]:self.text["raw"] + self.text["raw_size"]]
        self.text_va = self.text["va"]

        # Function boundaries from pdata (x86-64 exception table).
        ranges = []
        for f in getattr(self.pe, "DIRECTORY_ENTRY_EXCEPTION", []):
            lo, hi = f.struct.BeginAddress, f.struct.EndAddress
            if hi > lo:
                ranges.append((lo, hi))
        ranges.sort()
        self.ranges = ranges
        self.starts = [r[0] for r in ranges]
        # Membership testing for every call site must be O(1), not a linear
        # scan of ~300k function starts for ~1.7M calls.
        self.start_set = set(self.starts)

        self.iat: dict[int, tuple[str, str]] = {}
        self.imports: list[dict] = []
        for dll in getattr(self.pe, "DIRECTORY_ENTRY_IMPORT", []):
            name = dll.dll.decode("ascii", "replace")
            for idx, imp in enumerate(dll.imports):
                slot = dll.struct.FirstThunk + idx * 8
                func = imp.name.decode("ascii", "replace") if imp.name else f"ordinal#{imp.ordinal}"
                self.iat[slot] = (name, func)
                self.imports.append({"dll": name, "name": func, "iat_rva": slot})

    def function_at(self, rva: int):
        i = bisect.bisect_right(self.starts, rva) - 1
        if i >= 0:
            lo, hi = self.ranges[i]
            if lo <= rva < hi:
                return lo, hi
        return None

    def bytes_at(self, rva: int, size: int) -> bytes:
        off = rva - self.text["va"]
        return self.text_bytes[off:off + size]

    def file_offset(self, rva: int) -> int:
        return self.text["raw"] + (rva - self.text["va"])

    def section_at(self, rva: int):
        for s in self.sections:
            if s["rva"] <= rva < s["rva"] + max(s["raw_size"], s["virtual_size"]):
                return s["name"]
        return None


def find_bytes(haystack: bytes, needle: bytes):
    pos = 0
    while True:
        pos = haystack.find(needle, pos)
        if pos < 0:
            return
        yield pos
        pos += 1


# Import thunks: ff 25 <disp32> jmp qword ptr [rip+disp]
def find_thunks(img: Image):
    thunks: dict[int, tuple[str, str]] = {}
    for i in find_bytes(img.text_bytes, b"\xff\x25"):
        if i + 6 > len(img.text_bytes):
            continue
        disp = struct.unpack_from("<i", img.text_bytes, i + 2)[0]
        rva = img.text_va + i
        target = rva + 6 + disp
        if target in img.iat:
            thunks[rva] = img.iat[target]
    return thunks


# Calls: e8 <rel32>, ff 15 <disp32> call qword ptr [rip+disp]
def find_calls(img: Image, thunks: dict[int, tuple[str, str]]):
    calls = []
    data = img.text_bytes
    va = img.text_va
    for i in find_bytes(data, b"\xe8"):
        if i + 5 > len(data):
            continue
        rel = struct.unpack_from("<i", data, i + 1)[0]
        rva = va + i
        target = rva + 5 + rel
        fn = img.function_at(rva)
        api = thunks.get(target)
        calls.append({
            "kind": "direct",
            "rva": rva,
            "target": target,
            "api": api,
            "function": fn[0] if fn else None,
            "offset": img.file_offset(rva),
        })
    for i in find_bytes(data, b"\xff\x15"):
        if i + 6 > len(data):
            continue
        disp = struct.unpack_from("<i", data, i + 2)[0]
        rva = va + i
        target = rva + 6 + disp
        fn = img.function_at(rva)
        calls.append({
            "kind": "iat",
            "rva": rva,
            "target": target,
            "api": img.iat.get(target),
            "function": fn[0] if fn else None,
            "offset": img.file_offset(rva),
        })
    return calls


def disasm_range(img: Image, start_rva: int, end_rva: int, md=None):
    md = md or capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    md.detail = True
    code = img.bytes_at(start_rva, min(end_rva - start_rva, 4 << 20))
    base = img.base + start_rva
    return list(md.disasm(code, base))


def write_json(path: Path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("w", encoding="utf-8") as f:
        json.dump(value, f, indent=1, ensure_ascii=False)


def build_inventory(img: Image, calls, thunks):
    by_api = collections.Counter()
    api_calls = collections.defaultdict(list)
    by_function = collections.defaultdict(lambda: collections.Counter())
    graph = collections.defaultdict(set)
    for c in calls:
        if c["api"]:
            dll, name = c["api"]
            key = f"{dll}!{name}"
            by_api[key] += 1
            api_calls[key].append({"rva": HEX(c["rva"]), "fn": c["function"] and HEX(c["function"]),
                                   "kind": c["kind"], "offset": c["offset"]})
            if c["function"] is not None:
                by_function[c["function"]][key] += 1
        elif c["kind"] == "direct" and c["function"] is not None and c["target"] in img.start_set:
            graph[c["function"]].add(c["target"])

    inv = {
        "artifact": {"path": str(img.path), "size": img.size, "sha256": sha256(img.path)},
        "backup": {"path": str(BACKUP), "sha256": sha256(BACKUP) if BACKUP.exists() else None},
        "image_base": HEX(img.base),
        "sections": img.sections,
        "imports": {"dlls": collections.Counter(i["dll"] for i in img.imports),
                    "count": len(img.imports)},
        "functions": {"count": len(img.ranges),
                      "covered_bytes": sum(hi - lo for lo, hi in img.ranges)},
        "thunks": {HEX(k): f"{v[0]}!{v[1]}" for k, v in thunks.items()},
        "api_call_counts": dict(by_api.most_common()),
    }
    write_json(OUT / "inventory.json", inv)
    write_json(OUT / "api_callsites.json", api_calls)
    write_json(OUT / "function_api_counts.json", {HEX(k): dict(v) for k, v in by_function.items()})
    write_json(OUT / "call_graph.json", {HEX(k): [HEX(x) for x in sorted(v)] for k, v in graph.items()})
    return inv, by_api, api_calls, by_function, graph


# Selected functions: contain memory/GPU/file/shader API calls.
MEMORY = re.compile(r"^(XMem|Virtual|Heap|Local|Global|NtAllocate|NtFree|MapView|UnmapView|CreateFileMapping)", re.I)
GPU = re.compile(r"^(D3D12|D3D11|DXGI|CreateDXGIFactory|PFN_)", re.I)
SHADER = re.compile(r"(Shader|Pipeline|Compile|Reflect|DXIL|DXBC)", re.I)
STREAM = re.compile(r"^(ReadFile|WriteFile|CreateFile|GetOverlapped|CancelIo|DeviceIoControl|SetFilePointer)", re.I)


def classify(api: str):
    tags = []
    if MEMORY.search(api): tags.append("memory")
    if GPU.search(api): tags.append("gpu")
    if SHADER.search(api): tags.append("shader")
    if STREAM.search(api): tags.append("stream")
    return tags


def interesting_functions(by_function):
    result = []
    for fn, counts in by_function.items():
        tags = set()
        for api in counts:
            tags.update(classify(api))
        if tags:
            result.append((fn, sorted(tags), sum(counts.values())))
    result.sort(key=lambda x: -x[2])
    return result


def dump_functions(img: Image, funcs, api_calls, limit=400):
    d = OUT / "functions"
    d.mkdir(parents=True, exist_ok=True)
    index = []
    # Reverse index: function -> api callsites.
    fn_calls = collections.defaultdict(list)
    for api, sites in api_calls.items():
        for s in sites:
            if s["fn"]:
                fn_calls[int(s["fn"], 16)].append((api, s))
    for fn, tags, n in funcs[:limit]:
        rng = img.function_at(fn)
        if not rng:
            continue
        lines = [f"# function {HEX(fn)} range {HEX(rng[0])}..{HEX(rng[1])} tags={','.join(tags)}",
                 f"# file offset {img.file_offset(fn)}", "# API calls:"]
        for api, site in fn_calls.get(fn, []):
            lines.append(f"#  {site['rva']} {api} ({site['kind']})")
        lines.append("")
        for insn in disasm_range(img, rng[0], rng[1]):
            lines.append(f"{insn.address:#x}  {insn.bytes.hex():<20} {insn.mnemonic:<8} {insn.op_str}")
        p = d / f"fn_{fn:x}.txt"
        p.write_text("\n".join(lines), encoding="utf-8")
        index.append({"function": HEX(fn), "tags": tags, "api_calls": n,
                      "file": str(p), "size": rng[1] - rng[0]})
    write_json(OUT / "function_dump_index.json", index)


# Large constants relevant to console RAM and GPU addresses.
INTERESTING_IMM = {
    0x40000000, 0x80000000, 0xC0000000, 0x100000000, 0x180000000, 0x200000000,
    0x400000000, 0x800000000, 0x1000000000, 0x10000000000, 0xFFFFFFFF00000000,
}


def scan_constants(img: Image, funcs):
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    md.detail = True
    found = []
    total = 0
    for fn, _tags, _n in funcs:
        rng = img.function_at(fn)
        if not rng or rng[1] - rng[0] > (1 << 20):
            continue
        for insn in md.disasm(img.bytes_at(rng[0], rng[1] - rng[0]), img.base + rng[0]):
            total += 1
            for op in insn.operands:
                if op.type == capstone.x86.X86_OP_IMM and (op.imm in INTERESTING_IMM or abs(op.imm) >= 0x40000000):
                    found.append({"rva": HEX(insn.address - img.base), "fn": HEX(fn),
                                  "insn": f"{insn.mnemonic} {insn.op_str}", "imm": HEX(op.imm & 0xFFFFFFFFFFFFFFFF)})
    write_json(OUT / "constants.json", {"instructions_scanned": total, "hits": found})
    return found


def scan_strings(img: Image):
    patterns = [b"XMem", b"xmem", b"VirtualAlloc", b"shader", b"Shader", b"pipelin", b"residen",
                b"Residen", b"stream", b"Stream", b"Gpu", b"GPU", b"texture", b"Texture", b"Vram",
                b"VRAM", b"memory", b"Memory", b"tile", b"Tile", b"heap", b"Heap"]
    results = []
    for s in img.sections:
        if s["raw_size"] == 0:
            continue
        blob = img.data[s["raw"]:s["raw"] + s["raw_size"]]
        for pat in patterns:
            for i in find_bytes(blob, pat):
                start = max(0, i - 48)
                end = min(len(blob), i + 160)
                chunk = blob[start:end]
                text = "".join(chr(c) if 32 <= c < 127 else "." for c in chunk)
                results.append({"section": s["name"], "rva": HEX(s["rva"] + i),
                                "offset": s["raw"] + i, "pattern": pat.decode("ascii", "replace"),
                                "context": text})
    write_json(OUT / "strings.json", results)
    return results


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--all", action="store_true")
    ap.add_argument("--inventory", action="store_true")
    ap.add_argument("--functions", action="store_true")
    ap.add_argument("--constants", action="store_true")
    ap.add_argument("--strings", action="store_true")
    args = ap.parse_args()
    if not any(vars(args).values()):
        args.all = True
    OUT.mkdir(parents=True, exist_ok=True)
    img = Image(GAME)
    print(f"image base {HEX(img.base)} sections={len(img.sections)} imports={len(img.imports)} funcs={len(img.ranges)}", flush=True)
    print("finding thunks...", flush=True)
    thunks = find_thunks(img)
    print(f"{len(thunks)} import thunks", flush=True)
    print("finding calls...", flush=True)
    calls = find_calls(img, thunks)
    print(f"{len(calls)} calls", flush=True)
    inv, by_api, api_calls, by_function, graph = build_inventory(img, calls, thunks)
    print("inventory written", flush=True)
    if args.all or args.functions or args.constants:
        funcs = interesting_functions(by_function)
        write_json(OUT / "interesting_functions.json",
                   [{"function": HEX(f), "tags": t, "api_calls": n} for f, t, n in funcs])
        print(f"{len(funcs)} functions with memory/gpu/shader/stream calls", flush=True)
    if args.all or args.functions:
        print("dumping function disassembly...", flush=True)
        dump_functions(img, funcs, api_calls)
        print("function dumps written", flush=True)
    if args.all or args.constants:
        print("scanning constants...", flush=True)
        found = scan_constants(img, funcs)
        print(f"{len(found)} large constants", flush=True)
    if args.all or args.strings:
        print("scanning strings...", flush=True)
        results = scan_strings(img)
        print(f"{len(results)} string hits", flush=True)
    print("done", flush=True)


if __name__ == "__main__":
    main()
