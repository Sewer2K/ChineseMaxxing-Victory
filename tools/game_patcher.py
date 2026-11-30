#!/usr/bin/env python3
"""Idempotent, byte-checked patcher for game_scarlett_master.exe.

Read-only until --apply is given. Every apply copies the current executable to
E:\\game-backups first and records the exact byte ranges changed. A patch is
refused unless every expected byte matches. --revert restores those bytes.

Examples:
  python game_patcher.py --verify
  python game_patcher.py --apply stream-ring
  python game_patcher.py --revert stream-ring
  python game_patcher.py --status
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
from pathlib import Path

GAME = Path(r"E:\GTA6.Xbox.v1.0.2.1-PersonalDump\game_scarlett_master.exe")
BACKUP = Path(r"E:\game-backups\game_scarlett_master.exe")
STATE = Path(r"E:\game-backups\patch-state.json")
IMAGE_BASE = 0x140000000
ORIGINAL_SHA256 = "E95020B2FA4A721DB3DF59FDECF75621730AC559D8835252F6C3B658D5A08993"

# Each entry: image-relative virtual address -> (original bytes, patched bytes).
# All byte strings are verified against the live file before any write.
PATCHES = {
    "stream-ring": {
        "description": "Streaming batch ring 16 -> 32 (ReV docs candidate 1)",
        "bytes": {
            0x28CB7E7: (bytes.fromhex("b980000000"), bytes.fromhex("b900010000")),  # mov ecx,80h -> 100h
            0x28CB865: (bytes.fromhex("80f910"), bytes.fromhex("80f920")),          # cmp cl,10h -> 20h
        },
    },
    "tex-caps-x2": {
        "description": "Texture job list caps x2 (ReV docs candidate 2)",
        "bytes": {
            0x3BDD9B8: (bytes.fromhex("41b900040000"), bytes.fromhex("41b900080000")),  # r9d 400h -> 800h
            0x3BDD9BE: (bytes.fromhex("ba00020000"), bytes.fromhex("ba00040000")),      # edx 200h -> 400h
            0x3BDD9C3: (bytes.fromhex("41b880000000"), bytes.fromhex("41b800010000")),  # r8d 80h -> 100h
        },
    },
    "series-s-pool-3g": {
        "description": "Series S texture level pool 3977 MB -> 3072 MB (visual/quality trade-off)",
        "bytes": {
            0x24796D3: (bytes.fromhex("41b9000090f8"), bytes.fromhex("41b9000000c0")),  # mov r9d,0xf8900000 -> 0xc0000000
        },
    },
    "series-s-pool-2g": {
        "description": "Series S texture level pool 3977 MB -> 2048 MB (more aggressive)",
        "bytes": {
            0x24796D3: (bytes.fromhex("41b9000090f8"), bytes.fromhex("41b900000080")),  # mov r9d,0xf8900000 -> 0x80000000
        },
    },
    "ring-budget-256": {
        "description": "Stream ring in-flight budget 512 MB -> 256 MB",
        "bytes": {
            0x4F2A483: (bytes.fromhex("4881fa00000020"), bytes.fromhex("4881fa00000010")),
        },
    },
    "flush-nop": {
        "description": "Skip the descriptor-heap clwb write-back loop (RVA 0x4ECC830). On x86 PC the heap is coherent and the layer mirrors descriptors into D3D12 heaps; the clwb loop is redundant. Byte-checked and reversible.",
        "bytes": {
            0x4ECC830: (bytes.fromhex("4883ec2849"), bytes.fromhex("c3cccccccc")),
        },
    },
}


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 22), b""):
            h.update(chunk)
    return h.hexdigest().upper()


def rva_to_offset(pe, rva: int) -> int:
    for s in pe.sections:
        if s.VirtualAddress <= rva < s.VirtualAddress + max(s.Misc_VirtualSize, s.SizeOfRawData):
            return s.PointerToRawData + (rva - s.VirtualAddress)
    raise ValueError(f"RVA {rva:#x} is not in any section")


def load_pe(path: Path):
    import pefile
    return pefile.PE(str(path))


def read_state() -> dict:
    if not STATE.exists():
        return {"applied": {}, "original_sha256": ORIGINAL_SHA256}
    return json.loads(STATE.read_text(encoding="utf-8"))


def write_state(state: dict) -> None:
    STATE.parent.mkdir(parents=True, exist_ok=True)
    STATE.write_text(json.dumps(state, indent=2), encoding="utf-8")


def check(state: dict, data: bytearray, pe, names: list[str], patched: bool) -> list[tuple[int, bytes, bytes]]:
    changes = []
    for name in names:
        p = PATCHES[name]
        for rva, (original, new) in p["bytes"].items():
            off = rva_to_offset(pe, rva)
            want = new if patched else original
            got = bytes(data[off:off + len(want)])
            if got != want:
                raise SystemExit(
                    f"{name}: at RVA {rva:#x} (file offset {off:#x}) expected "
                    f"{want.hex()}, found {got.hex()}; refusing to touch the file"
                )
            changes.append((off, original, new))
    return changes


def write_file(changes: list[tuple[int, bytes, bytes]], patched: bool) -> None:
    # Windows refused os.replace on this file (WinError 5) even though it is
    # writable; write only the verified byte ranges in place instead. The
    # original piece is copied to E:\game-backups before this is called.
    with GAME.open("r+b") as f:
        for off, original, new in changes:
            f.seek(off)
            f.write(new if patched else original)
        f.flush()
        os.fsync(f.fileno())


def do_verify(pe, data) -> None:
    print(f"game: {GAME}\nsha256: {sha256(GAME)}")
    print(f"backup: {BACKUP}\nsha256: {sha256(BACKUP) if BACKUP.exists() else 'MISSING'}")
    for name, p in PATCHES.items():
        marks = []
        for rva, (original, new) in p["bytes"].items():
            off = rva_to_offset(pe, rva)
            got = bytes(data[off:off + len(original)])
            mark = "original" if got == original else ("patched" if got == new else "UNKNOWN")
            marks.append(f"{rva:#x}:{mark}")
        print(f"{name:22} {p['description']}\n    {', '.join(marks)}")


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--verify", action="store_true")
    ap.add_argument("--status", action="store_true")
    ap.add_argument("--apply", nargs="+", metavar="NAME")
    ap.add_argument("--revert", nargs="+", metavar="NAME")
    args = ap.parse_args()
    if not any([args.verify, args.status, args.apply, args.revert]):
        args.verify = True

    state = read_state()
    if args.verify:
        do_verify(load_pe(GAME), bytearray(GAME.read_bytes()))
    if args.status:
        print("state file:", STATE)
        print(json.dumps(state, indent=2))
    if args.apply:
        unknown = [n for n in args.apply if n not in PATCHES]
        if unknown:
            raise SystemExit(f"unknown patch names: {unknown}; known: {list(PATCHES)}")
        data = bytearray(GAME.read_bytes())
        pe = load_pe(GAME)
        changes = check(state, data, pe, args.apply, patched=False)
        stamp = hashlib.sha256(str(list(args.apply)).encode()).hexdigest()[:8]
        copy = BACKUP.with_name(f"game_scarlett_master.exe.pre-{stamp}")
        shutil.copy2(GAME, copy)
        for off, _original, new in changes:
            data[off:off + len(new)] = new
        write_file(changes, True)
        for name in args.apply:
            state["applied"][name] = {"bytes": {hex(rva): PATCHES[name]["bytes"][rva][1].hex()
                                                for rva in PATCHES[name]["bytes"]},
                                      "backup": str(copy)}
        write_state(state)
        print(f"applied {', '.join(args.apply)}; previous exe saved to {copy}")
        print(f"new sha256: {sha256(GAME)}")
    if args.revert:
        unknown = [n for n in args.revert if n not in PATCHES]
        if unknown:
            raise SystemExit(f"unknown patch names: {unknown}")
        data = bytearray(GAME.read_bytes())
        pe = load_pe(GAME)
        changes = check(state, data, pe, args.revert, patched=True)
        copy = BACKUP.with_name("game_scarlett_master.exe.before-revert")
        shutil.copy2(GAME, copy)
        for off, original, _new in changes:
            data[off:off + len(original)] = original
        write_file(changes, False)
        for name in args.revert:
            state["applied"].pop(name, None)
        write_state(state)
        print(f"reverted {', '.join(args.revert)}; previous exe saved to {copy}")
        print(f"restored sha256: {sha256(GAME)}")


if __name__ == "__main__":
    main()
