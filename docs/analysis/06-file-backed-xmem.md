# File-backed title physical pages (no pagefile commit)

Change made in `E:\VIctory-NVIDIA-main\crates\victory-hle\src\modules\xmem.rs`,
built into `target\release\victory.exe` and installed in the game folder.

## What changed

`XMemAllocatePhysicalPages` used to create a pagefile-backed section:

```
CreateFileMappingW(INVALID_HANDLE_VALUE, ..., PAGE_READWRITE | SEC_RESERVE, ...)
```

Every page the title later committed became Windows commit charge. That is why
the game's commit grew to ~17.8 GB and system commit to ~39 GB while only
~6.4 GB was resident.

It now creates, by default, a **file-backed section** in a sparse file under
`E:\victory\xmem\pages-<pid>-<n>.bin`:

```
OpenOptions::create_new(...).set_len(size)
CreateFileMappingW(file_handle, ..., PAGE_READWRITE, ...)
```

A file-backed view is committed from the start and is **not charged against
the pagefile**. The title's addresses, aliases, CPU views and GPU heap
eligibility are unchanged (`title_memory_section(..., committed=true)`).
`commit()` now skips `VirtualAlloc(MEM_COMMIT)` for these sections.

* Switch: `VICTORY_XMEM_FILE=0` restores the old pagefile path. The portable
  launcher exposes it as the word `pagefile` for A/B testing:
  `victory-play.cmd pagefile`.
* Fallback: if the sparse file cannot be made (for example E: is full), the
  code logs a warning and falls back to the old section rather than failing.
* Cleanup: each section's file is deleted when the last slice drops it.
* The files are sparse: their logical length is large (the 3,977 MB level pool
  section is 4,170,186,752 bytes), but unwritten pages do not use disk space.
  Watch free space on E: while testing.

## Validation

* `cargo check -p victory-hle`: clean.
* `cargo test -p victory-hle --lib modules::xmem`: 22 passed, 1 benchmark
  ignored, 0 failed.
* First run with the change: log line
  `physical pages backed by a sparse file (VICTORY_XMEM_FILE) pages=... path=E:\victory\xmem\...`
  for four sections; `overlay active`, no commit-limit error.

## Comparison numbers

| Stage | Old pagefile sections | File-backed sections |
|---|---|---|
| Title screen, game commit | ~7.9 GB | ~5.8 GB |
| Title screen, system commit | ~29.4 GB | ~23.0 GB |
| Free physical RAM | ~2.4 GB | ~5.4 GB |

The in-game comparison (same save/location) is the real test. The expectation
is that system commit no longer climbs toward the 46 GB limit as streaming
touches more pages.

## Restore

* Previous `victory.exe` (with the egui HUD but before this change):
  `E:\victory\backup\victory-before-filebacked.exe`.
* The game executable itself still has the `stream-ring` patch applied;
  `python E:\victory\analysis\game_patcher.py --verify` reports it.

Shader handling was not changed. The two compute-program warnings about wave64
programs being dropped by the wave32 translator are unrelated to this change.
