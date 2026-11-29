# Layer-side XMem behaviour (source evidence, NVIDIA fork)

Inspected `E:\VIctory-NVIDIA-main\crates\victory-hle\src\modules\xmem.rs`
(unmodified except our earlier accounting fix).

## The 16 GiB reservations are not the failing allocation

`XMemVirtualAlloc` (lines 94–203):

* For a 64 KiB-page reservation with no `MEM_COMMIT`, it uses
  `MEM_RESERVE | MEM_RESERVE_PLACEHOLDER` and `PAGE_NOACCESS`
  (lines 120–136). Physical pages are mapped into it later by
  `XMemMapPhysicalPages`.
* The title's 32-bit heap request (`kind 0x42000`, no 64 KiB page bits) is
  "not `placeholder` above, though the host makes a placeholder of it all the
  same" (lines 198–200).
* `victory_gpu::title_memory_allocated` is only called when `!placeholder`
  (line 191).

That matches the static finding that `0x1E1CF60` reserves 16 GiB on Series S /
24 GiB on Series X, and explains why the log's two 16 GB lines are mostly
virtual address space. Do not shrink them.

## The commit that failed is physical pages

`XMemAllocatePhysicalPages` (lines 734–799) creates a pagefile-backed section:

```
CreateFileMappingW(INVALID_HANDLE_VALUE, ...,
    PAGE_READWRITE | if on_wine() { SEC_COMMIT } else { SEC_RESERVE },
    size_high, size_low, null)
```

* Its comment says the title asks for "6.1 GiB at once, which a busy host often
  cannot commit (error 1450)" (lines 747–750).
* With `SEC_RESERVE`, pages commit when mapped/written (the `committed` bitmap at
  line 784 tracks this), so physical-page mapping is what turns title activity
  into Windows commit charge.
* The observed failure, `committing 4170186752 bytes ... paging file too small`
  while system commit was 44.5/46.2 GiB, happened when a second instance was
  also using ~20 GiB commit. With one instance, commit was ~18–20 GiB.

Thus the host RAM target (~10–12 GiB) depends mainly on how many physical pages
the title maps/uses at once, plus the layer's mirrors of those pages. The Series
S texture level pool of 3,977 MB is the largest single title-side knob we have
identified for that, and the game itself chooses what to drop when it is lower.

## Shaders are not the memory fix

ReVIctoryN's `docs/shader-status.md` census: 26,180 programs translate, emit,
validate and make pipelines; 19,112 created in runs all succeed. The remaining
shader cost is pipeline creation/state, not raw console code that could be run
natively (Windows drivers do not accept it). Do not mix shader work into the
first memory patch.

## Consequences for patch order

1. Verify and patch the title's streaming ring first (picture-neutral, no RAM
   semantics change).
2. If job lists still stall, raise texture job list caps.
3. Only if VRAM/host copies remain the wall, lower the Series S level pool and
   check screenshots for missing detail.
4. Layer-side changes (VRAM ledger/eviction, soft page table) are a separate,
   larger experiment; they preserve console semantics but change many paths.
