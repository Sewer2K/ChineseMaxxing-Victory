# Making the Series S dump behave like a PC game: scope and first evidence

Date: 2026-11-29. Artifact: `game_scarlett_master.exe` 1.0.2.1, 120,181,760 bytes.

## Integrity

| Path | SHA-256 |
|---|---|
| `E:\GTA6.Xbox.v1.0.2.1-PersonalDump\game_scarlett_master.exe` | `E95020B2FA4A721DB3DF59FDECF75621730AC559D8835252F6C3B658D5A08993` |
| `E:\game-backups\game_scarlett_master.exe` | `E95020B2FA4A721DB3DF59FDECF75621730AC559D8835252F6C3B658D5A08993` |

The game executable is still untouched. Every future patch must be written to a
separate file first, with its original bytes recorded, and verified against this
hash before the live file is replaced. No game file has been modified in this pass.

## What “PC-native” would actually require

The title assumes a console memory model:

1. `XMemVirtualAlloc` reserves a large address range (Series S: 16 GiB; Series X:
   24 GiB) with `XMEM_MAPPABLE`/`XMEM_GRAPHICS`.
2. `XMemAllocatePhysicalPages` hands out opaque 64 KiB page numbers.
3. `XMemMapPhysicalPages` / `XMemMapPhysicalPagesScatter` map those pages into
   the CPU address range. The same physical page can have several aliases, and
   all aliases are the *same bytes*, not copies.
4. `CopyPageMappingsX` / `CopyPageMappingsBatchX` / `ClearPageMappingsX` update
   the GPU page tables separately, at a point on a GPU queue, with TLB flush and
   ordering guarantees.
5. Residency is owned by the title: mapping a texture's pages is the residency
   decision. There is no OS demand paging in the console contract.

A PC has system RAM and VRAM, separate page tables, and a moving DXGI budget.
There is no single switch that turns this console title into a normal PC game.
A faithful implementation has to either:

* preserve the console semantics and make the layer's mirrors/copies coherent
  and cheap (what VIctory does), or
* rewrite the title's memory/streaming/shader code extensively.

Static analysis can find **specific, safe patches** inside the first category:
reduce avoidable duplication, lower the title's own texture pool where the
console allowed more, remove stalls, and correct how the layer mirrors GPU
writes. It cannot make the game stop needing the unified-memory contract.

## Prior reverse-engineering evidence (ReVIctoryN docs; to verify with our own scan)

These are useful leads, not yet conclusions from our own Python index:

* `docs/xbox-api-notes.md` lines 365–435: the XMem/GPU page-mapping contract
  quoted above; lines 437–510: the soft-page-table invariant and every source
  that must invalidate host copies; lines 512–671: residency/VRAM policy,
  including 4.3 GB of targets, 2.9 GB of title-filled texture blocks, and a
  budget that fell from 15.4 GB to 11.2–12.2 GB as other programs took VRAM.
* `docs/title-patch-candidates.md` lines 28–166: concrete title patch candidates
  with image-relative offsets: streaming batch ring 16→32 at `+0x28cb7d0`,
  texture job list caps at `+0x3bdd9b0`, texture level pool limit at
  `+0x2479690`, ring budget at `+0x4f2a440`, job worker counts at `+0x6188d28`
  (unsafe), and measured notes on which are not binding.
* `docs/streaming-paths.md`: two complete implementations of texture streaming;
  the “soft pages” path is a major rework and is not an AMD-only trick, but its
  defaults performed badly on this RTX 5060, so it must be tested, not assumed.
* Switch inventory: 390 shared `VICTORY_*` names, 118 NVIDIA-only, 300
  ReVIctoryN-only. ReVIctoryN-only memory/GPU/stream switches include
  `VICTORY_SOFT_PAGES`, `VICTORY_TITLE_PUMP_*`, `VICTORY_TITLE_STREAM_RING`,
  `VICTORY_TITLE_TEX_JOB_CAPS`, `VICTORY_VRAM_*`, `VICTORY_JOIN_BARRIERS`,
  `VICTORY_PRECISE_BARRIERS`, `VICTORY_ASYNC_ALIAS`, `VICTORY_SUBMIT_PREP`,
  `VICTORY_JOIN_SEND`, `VICTORY_EVICT_FOR_ROOM`, `VICTORY_TRIM_IDLE`.

## First verification from the executable itself

`E:\victory\analysis\manual\alloc_funcs.txt`, function `0x1e1cf60`:

```
call     0x140075140          ; console/model query
xor      al, 1
movzx    esi, al
or       rsi, 2
shl      rsi, 0x21            ; 2<<33 = 16 GiB (Series S), 3<<33 = 24 GiB
...
mov      r9d, 0x21
mov      rdx, rsi             ; size
mov      r8d, 0x20402000      ; flags
mov      dword ptr [rsp+0x20], 4
call    XMemVirtualAlloc
```

`0x1e6c110` reserves the same size passed in by its caller. The log's two
“16384 MB” lines are these reservations. They are mostly virtual address space,
not the 4,170 MB physical-page commit that failed at startup. **Do not patch
these first**: shrinking them would move the title's entire GPU address layout.

The failing commit is a separate allocation, logged as
`title memory asked for as protection 0x2004, kind 0x42000, flags 0x23: 3977 MB`,
which is consistent with the Series S heap/level budget described in the ReV
docs (3,977 MB level pool). That is a much better first patch candidate, and it
is already on our radar as `VICTORY_TITLE_TEX_POOL_MB` in ReVIctoryN.

## Work plan

1. Finish the Python-only whole-image index (imports, function boundaries, API
   call sites, large constants, shader/memory strings, per-function dumps).
2. Verify the documented patch offsets and identify the exact instructions and
   byte patterns for the physical-page/level-pool and streaming changes.
3. Trace the shader/pipeline path separately: how the title creates pipeline
   state and shader bytecode, and where Victory translates it. That is a
   different problem from memory and should not be mixed into the first patch.
4. Write an idempotent patch/restore tool with expected-byte checks.
5. Test one title patch at a time, with the same save/location and the same
   launcher switches, and record host commit, resident bytes, fps, p90, and
   card busy. Revert immediately on regression.
