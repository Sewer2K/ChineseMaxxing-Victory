# ChineseMaxxing-Victory

This fork is the user's tuned build of `VIctory-NVIDIA`, prepared for an
RTX 5060 (8 GB VRAM) / 16 GB RAM PC. It keeps the NVIDIA/DLSS path and changes
only the pieces listed below. No game assets are included.

## Build state at this commit

* Series S profile, 720-line scene rendered to a 1920x1080 picture with DLSS
  Quality, frame generation off.
* Game executable: **original, unpatched**. The `stream-ring` experiment was
  tested and reverted; `python tools/game_patcher.py --verify` must report every
  site as `original`.
* Layer changes are in `crates/` and are built by
  `cargo build --release -p victory`.

## Changes in this fork

1. **egui F3 HUD.** `crates/victory-gpu/src/overlay.rs`, `overlay/hud.rs` and
   `overlay/paint.rs` replace the old bitmap-text panel with a compact
   violet-plum card: FPS, frame ms, p90/max, a rose frame-time graph, GPU busy,
   submit, VRAM and pipelines. egui 0.33.3 is pinned in `Cargo.toml`.
2. **Portable launcher.** `scripts/portable/victory-play.cmd` and
   `victory-shaders.cmd` run from the game folder. They keep paths on E:, force
   `VICTORY_HOST_WAVE=32` and DLSS Quality through `--set`, and offer words such
   as `framegen`, `preload` and the A/B switches `mapruns` and `widemerge`.
   The smoothest tested configuration is
   `victory-play.cmd mapruns widemerge`.
3. **E: by default.** `victory-core/config.rs`, `apps/victory/src/play.rs` and
   `host/menu.rs` use `E:\victory` for cache, saves and settings so nothing game
   related is written to C:.
4. **Title-only XMem accounting.** `victory-hle/src/modules/xmem.rs` reports
   the title's own usage rather than the whole process commit.
5. **Launcher A/B switches** for the copy/mapping path:
   * `mapruns` sets `VICTORY_MAP_RUNS=1`, mapping runs of consecutive 64 KiB
     pages through one host view instead of one view per page.
   * `widemerge` sets `VICTORY_WIDE_MERGE=1`, merging shader writes into title
     memory on several threads.
   Both existed in the layer but were off; the launcher exposes them without
   source changes. With both on, long stutter spikes were much reduced.
6. **Prewarm/preload workflow.** `victory-shaders.cmd` / `play --preload` and
   `victory.exe warm --used` are used before play. They produced 3,800 warmed
   pipelines and 15,958/15,978 cached load-time pipelines on this machine.

## Experiments that were tried and reverted

* **Streaming ring 16 -> 32** (`stream-ring` in `tools/game_patcher.py`): more
  DirectStorage batches in flight, but in-game measurements got worse (about
  6-10 fps against 14-17). Reverted; game exe restored to its original hash.
* **File-backed XMem sections** (sparse files under `E:\victory\xmem` instead of
  pagefile-backed sections): removed Windows commit charge but crashed in a
  separate startup callback path. Source and exe were reverted; the A/B proved
  the crash was not caused by the backing store.
* **ICONIC's 80 ms shader-wait / `missed_wait` change**: ported, then reverted
  after A/B testing made the frame rate worse. `pipeline/make.rs` is back to the
  fork's original 500 ms budget and panic protection.
* **ICONIC's VRAM rewrite and shader translator changes**: not ported. The VRAM
  rules target 12/16 GB cards; this card has 8 GB.

## Tools and notes

* `tools/game_patcher.py` — byte-checked, reversible game-exe patcher. Always
  run `--verify` first; backups live under `E:\game-backups`.
* `tools/static_analyzer.py` — Python-only PE/capstone index (no Ghidra).
* `docs/analysis/` — reports on the static analysis, fork comparisons and the
  memory experiments.

## Build and test

```powershell
cargo build --release -p victory
copy target\release\victory.exe <game-folder>\victory.exe
<game-folder>\victory-shaders.cmd
<game-folder>\victory-play.cmd
```

F1 opens settings, F3 shows the HUD. Close the game window to stop. Only one
game instance should run at a time.
