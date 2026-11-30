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
   as `framegen` and `preload`. The four measured-best CPU/copy switches are
   **on by default** (`VICTORY_MAP_RUNS=1`, `VICTORY_WIDE_MERGE=1`,
   `VICTORY_JOIN_PARTS=16`, `VICTORY_JOIN_LISTS=128`,
   `VICTORY_REFUSED_KEEP=1`), so plain `victory-play.cmd` is the tuned
   configuration. `norefused` turns the last one off. Graphics are untouched.
3. **E: by default.** `victory-core/config.rs`, `apps/victory/src/play.rs` and
   `host/menu.rs` use `E:\victory` for cache, saves and settings so nothing game
   related is written to C:.
4. **Title-only XMem accounting.** `victory-hle/src/modules/xmem.rs` reports
   the title's own usage rather than the whole process commit.
5. **Launcher A/B switches** for the copy/mapping path, all on by default:
   * `nomapruns` turns off `VICTORY_MAP_RUNS=1`, which maps runs of consecutive
     64 KiB pages through one host view instead of one view per page.
   * `nowidemerge` turns off `VICTORY_WIDE_MERGE=1`, which merges shader writes
     into title memory on several threads.
   * `nojoinparts` drops `VICTORY_JOIN_PARTS=16` back to 8; `nojoinlists` drops
     `VICTORY_JOIN_LISTS=128` back to 48.
   * `join256` and `slot512` are further A/B candidates; both measured worse
     than the defaults in full runs and are kept only for experiments.
   These existed in the layer but were off; the launcher exposes them without
   source changes. With all four on, long stutter spikes were much reduced and
   settled in-game frames measured ~21-22 fps median (~45-47 ms) versus
   ~16-17 fps (~60 ms) before.
6. **Layer source fixes.** A prefix-max index for the asked-ahead write-watch
   ranges (`watch.rs`) and the upstream #2834 refused-range cache and #2971
   coalesced page parts. A matched 5-minute A/B of #2834 on a heavy populated
   scene (~7.5k draws, same build and switches otherwise) improved in-game
   median from 6.3 to 6.8 fps, prep from 38.9 to 35.2 ms, and >200 ms windows
   from 32.7% to 13.2%.
7. **Prewarm/preload workflow.** `victory-shaders.cmd` / `play --preload` and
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
* **More wide-refresh threads / spin** (`wide6`, `widespin`): slower and made a
  boat green; removed.
* **`VICTORY_JOIN_LISTS=256`**: slower in-game (19.8 vs 21.3 fps median) with
  more >100 ms windows; reverted to 128.
* **`VICTORY_SLOT_EVICT_MB=512`**: appeared faster only because the tested
  stretch had ~1,080 draws/frame versus ~2,000-2,400 in the default runs;
  aggregate in-game was slower (20.3 vs 21.3 fps) with more >100 ms windows.
  Reverted to the default 256 MB cap.

## Tools and notes

* `tools/game_patcher.py` — byte-checked, reversible game-exe patcher. Always
  run `--verify` first; backups live under `E:\game-backups`.
* `tools/static_analyzer.py` — Python-only PE/capstone index (no Ghidra).
* `tools/stutter_compare.py` — sampled-window frame-time comparison across
  run logs (>33/50/100/200/1000 ms, prep and copy-back medians).
* `tools/timeline.py` — per-minute frame-time breakdown to separate area
  transitions from settled play.
* `tools/settled_compare.py` — comparison restricted to settled windows, with
  draws/frame shown so lighter scenes are not mistaken for a faster build.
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
