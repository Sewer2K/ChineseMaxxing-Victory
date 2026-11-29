# ICONIC-GDK-NVIDIA and the PS5 comparison

## ICONIC-GDK-NVIDIA

Repo cloned to `E:\ICONIC-GDK-NVIDIA`; our fork `E:\VIctory-NVIDIA-main` is its
ancestor (`merge-base` = our HEAD `63b902f`). The fork has 12 commits on top.
Most are README/logo/rename; the code changes were imported in `ebf709a`.

README claim: same frame rate (19–23 rendered), but no multi-second shader
freezes, steadier frame times, and more card memory on 16 GB cards.

What is actually in the code:

| Change | Where | Port to our fork? |
|---|---|---|
| Non-screen pipeline wait budget 500 ms -> 80 ms | `pipeline/make.rs` `wait_budget()` | **Yes — done** |
| `missed_wait`: once a non-screen pipeline uses half the budget while still compiling, later frames skip waiting instead of freezing again | `pipeline/make.rs` `Pending`, `wait()` | **Yes — done** |
| Ray-tracing resolves get their own queue and are never waited on | `pipeline/make.rs` `no_wait`, `Queue::resolves` | No: ray tracing is off on our setup |
| VRAM accounting rewrite (`weighed`, `block_room`, `by_address_room`, target reserve) | `resource.rs` ~350 lines | No for now: tuned to 12/16 GB cards; our RTX 5060 has 8 GB |
| Warm (`victory warm --used`) and shader preload before play | README; our fork already has both | **Use them** — biggest practical stutter fix |
| Window title only | commit `498cf35` in `host.rs` | Cosmetic |
| Removes `catch_unwind` around pipeline build | `pipeline/make.rs` | No: it is a regression in our fork (panic safety) |
| Shader translator / IR changes | `victory-shader` | No: large and risky, not the memory problem |

The two ported changes are small and behaviour-only: they do not alter the
picture or the console memory contract. They are pending tests/build.

## AnyPS5 / KytyPS5 (Demon's Souls)

Search results show these are PS5 translation layers that recompile PS5 AGC/PS4
shaders to SPIR-V/Vulkan, keep large persistent pipeline caches, and precompile
shaders before play. Reports still describe ~29 GB RAM use and driver-specific
shader crashes. That is the same shape as our problem: the emulator must
implement the console's memory and shader semantics on PC hardware.

Important correction: PS5 and Xbox Series are **both unified-memory consoles**.
Running Demon's Souls on PC does not prove the title can be made to use a
normal PC memory model; the emulator still has to emulate unified memory and
then bridge to separate system/VRAM. The transferable trick is not a magic
memory patch — it is:
1. translate shaders once into PC shader code (Victory already does this);
2. persist a pipeline cache on disk (Victory has `shader_cache.rs`,
   `VICTORY_PIPELINE_BOOK=1`);
3. warm/precompile before play (our `victory warm --used` and
   `victory-shaders.cmd` / `--preload`);
4. keep the memory contract coherent with as few copies as possible.

So a “complete rewrite to native PC behaviour” is a multi-month emulator
project, not a single patch. The practical path here is incremental:
80 ms wait + skip-repeat (done), warm/preload, then one memory/VRAM change at a
time.

## Crash note

The null write at `victory-image+0x2215c35` is deliberate (`mov dword ptr [0],0`)
after testing a global function pointer. The pointer is registered by a
`use_lazy_views`-style setter; with our current switches it can be null. This is
independent of the file-backed experiment (the same crash reproduced with the
old pagefile path). A future fix is to make that callback unconditional or to
avoid the code path that calls it.
