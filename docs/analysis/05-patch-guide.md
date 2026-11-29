# Patch guide for this machine

Target: RTX 5060 (8,896 MB own memory reported as 7,896 MB usable), 16 GB system
RAM, 30 GB pagefile on C:, Series S, 720-line scene upscaled to 1080p with DLSS
Quality, frame generation off, saves/cache on E:, one game instance at a time.

Why one instance matters: with two instances the system commit hit 44.5/46.2 GiB
and the second run failed with "paging file too small". A single instance sits
around 18–20 GiB commit; our goal is to bring that down toward 10–12 GiB.

| Patch | What it changes | Expected effect here | Cost / risk |
|---|---|---|---|
| `stream-ring` | Streaming batch ring 16 → 32 batches. Two bytes: allocation `0x80 → 0x100`, loop bound `0x10 → 0x20`. | More DirectStorage batches can be in flight. When all 16 are full, the render thread waits for the oldest batch; on a fast NVMe/PC the reads finish before the title notices them. Doubling the ring reduces those waits and texture pop-in. No picture change, almost no RAM cost. | **Low.** First patch. Extra 16 batch objects come from the title's allocator; its loop stops safely if it cannot make them. |
| `tex-caps-x2` | Per-frame texture job list caps ×2: 1,024→2,048 pages (64→128 MB), 512→1,024 changes, 128→256 new textures. | Lets one frame carry more texture work. Useful if, after the ring patch, the title's 64 job lists still run out and textures arrive late. | **Medium-low.** More page mappings and copies in one frame can raise CPU time and peak commit. Test after `stream-ring`, not with it initially. |
| `series-s-pool-3g` | Series S texture level pool 3,977 MB → 3,072 MB (`mov r9d,0xf8900000 → 0xc0000000`). | Direct RAM knob. The title itself keeps fewer streamed texture levels, so fewer host copies/VRAM mirrors and less copy traffic. This is the patch aimed at the 10–12 GB goal. | **Visual trade-off.** Lower detail or pop-in possible; check screenshots. Use only after the picture-neutral patches. |
| `series-s-pool-2g` | Same, → 2,048 MB. | More aggressive RAM cut if 3 GB is not enough. | **Higher visual risk.** Reserve as fallback. |
| `ring-budget-256` | In-flight streaming byte budget 512→256 MB. | Caps peak commit spikes from streaming. ReVIctoryN measured ~90 MB typical while moving, one 489 MB spike while loading, so this is probably not binding. | **Low value.** Only if logs show the 512 MB limit is reached. |

## Why the 16 GB `XMemVirtualAlloc` calls are not patched

They reserve the console's virtual address space (16 GiB Series S, 24 GiB
Series X) with placeholders; they are not the 4 GB commit that failed. Shrinking
them would move the title's GPU address layout. The physical-page pool is the
real target.

## Native shaders: what is and is not possible

There are three different meanings:

1. **Run the console's shader bytecode directly on the RTX 5060.** Not possible.
   Windows D3D12 does not accept Xbox console shader ISA, and the GPUgeneration
   differs. ReVIctoryN's census found all 26,180 programs already translate,
   validate and produce pipelines; there is no hidden raw-shader path to unlock.
2. **Avoid per-frame shader/pipeline creation.** This is practical and is the
   real bottleneck if frames stall while new pipelines are made. VIctory already
   writes pipelines to `VICTORY_PIPELINE_BOOK` and can preload them:
   `victory-shaders.cmd` (or `victory-play.cmd preload`, or F1 PRELOAD SHADERS)
   compiles them before play so the NVIDIA driver cache answers during the run.
   Run this before judging the shader cost.
3. **Offline-translate every shader once and load a PC shader cache.** The
   translator already exists; making a persistent HLSL/DXIL pack on E: is a
   larger project. It would remove translation work, but it does **not** remove
   the unified-memory duplication, which is the main memory problem.

So: shaders are not the first fix. Preloading is the cheap "native-like" win;
the patch order above addresses memory/streaming first.

## Test order

1. Wait for the Python scan to finish (no game file is touched until then).
2. Apply `stream-ring` only. Run Series S, same save/location, 2–3 minutes.
   Record system commit/RAM, fps, p90 frame time, card busy, texture pop-in.
3. If job lists still stall, add `tex-caps-x2`.
4. If RAM/VRAM still high, add `series-s-pool-3g` and compare screenshots.
5. Preload shaders once and compare pipeline-compile hitches.

Revert any step that regresses. `python E:\victory\analysis\game_patcher.py --verify`
is always read-only.
