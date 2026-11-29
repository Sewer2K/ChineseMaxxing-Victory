# Verified title patch sites (Python, byte-level)

All offsets below are image RVAs (image base `0x140000000`). They were read from
the current executable and checked byte-for-byte by
`E:\victory\analysis\verify_title_offsets.py` and
`E:\victory\analysis\game_patcher.py --verify`. Output:
`E:\victory\analysis\memory-project\offset-verification.txt`.

## 1. Streaming batch ring: 16 -> 32

| RVA | Original bytes | Instruction | Patched bytes | Instruction |
|---|---|---|---|---|
| `0x28CB7E7` | `b9 80 00 00 00` | `mov ecx, 0x80` (16*8) | `b9 00 01 00 00` | `mov ecx, 0x100` (32*8) |
| `0x28CB865` | `80 f9 10` | `cmp cl, 0x10` | `80 f9 20` | `cmp cl, 0x20` |

The loop at `0x28CB810` creates one batch per slot. The count byte it increments
is used by the ring's users, so changing only the allocation size and loop bound
is enough. This is the ReVIctoryN candidate judged low-risk and already
implemented there as `VICTORY_TITLE_STREAM_RING`. It does not change picture
quality. **Best first patch.**

## 2. Texture job list caps x2

| RVA | Original | Instruction | Patched | Instruction |
|---|---|---|---|---|
| `0x3BDD9B8` | `41 b9 00 04 00 00` | `mov r9d, 0x400` (pages) | `41 b9 00 08 00 00` | `0x800` |
| `0x3BDD9BE` | `ba 00 02 00 00` | `mov edx, 0x200` (changes) | `ba 00 04 00 00` | `0x400` |
| `0x3BDD9C3` | `41 b8 80 00 00 00` | `mov r8d, 0x80` (new textures) | `41 b8 00 01 00 00` | `0x100` |

The loading-screen values at `0x3BDD9B3` (`0x100000`) are untouched. Higher caps
mean more page mappings and reads in a frame; ReVIctoryN only recommends this
with the ring patch. **Second patch, only if telemetry still shows the 64 job
lists running out.**

## 3. Series S texture level pool

Function `0x2479690` chooses the level pool by console model:

```
0x14247969b  mov eax, 0x40500000    ; Series X heap alternative
0x1424796a0  mov ecx, 0x73f00000
0x1424796a5  mov edx, 0xf600000
0x1424796aa  mov r9d, 0x1000000
0x1424796b0  mov r10d, 0x4000000
0x1424796b6  mov r8d, 0xc800000
0x1424796bc  movabs r11, 0x185c00000 ; 6236 MB (Series X)
0x1424796c6  cmovne rcx, rax
0x1424796cf  cmovne r10, r9
0x1424796d3  mov r9d, 0xf8900000     ; 3977 MB (Series S)
0x1424796d9  cmovne rdx, rax
0x1424796e2  cmovne r11, r9          ; Series S pool = r9
0x1424796e6  cmovne r8, rax
```

The failing startup commit was ~3977 MB, exactly this Series S pool. Reducing
`mov r9d, 0xf8900000` to `0xc0000000` (3072 MB) or `0x80000000` (2048 MB) would
make the title itself hold fewer texture levels, which in turn reduces the
host/VRAM mirror traffic. **This is a picture-quality trade-off and can cause
missing/low-detail textures.** Test only after measuring that the pool is the
binding pressure, not the layer's own copies.

## 4. Ring in-flight budget (probably not binding)

`0x4F2A483`: `cmp rdx, 0x20000000` (512 MB). ReVIctoryN measured at most 90 MB in
flight while moving (one 489 MB spike while loading), so leave it unless our
Series S logs show the budget is reached.

## 5. Do not patch (yet)

* `0x1E1CF60` / `0x1E6C110`: 16 GiB `XMemVirtualAlloc` reservations. Their size
  is `2 << 33` (Series S) or `3 << 33` (Series X). They are the console's address
  layout, not physical commit.
* Job worker counts at `0x6188D28` (8/5/1/1): fixed per-worker arrays would be
  overrun. Unsafe.
* Shader translation: ReVIctoryN's census found all 26,180 programs translate
  and validate. The Windows driver does not accept raw console shader code, so
  there is no worthwhile “native shader” patch here; the remaining cost is
  pipeline compilation and host state, not memory duplication.

## Patcher

`python E:\victory\analysis\game_patcher.py --verify` is read-only and reports
which sites are original/patched. `--apply NAME` refuses any unexpected byte,
copies the current exe into `E:\game-backups`, writes to a temporary file, then
atomically replaces the game exe. `--revert NAME` restores the original bytes
and records the change in `E:\game-backups\patch-state.json`. No game file has
been patched yet.
