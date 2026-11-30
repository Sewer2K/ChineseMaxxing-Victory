# ChineseMaxxing-Victory

A tuned Victory layer for running an **Xbox Series GTA VI dump** natively on Windows, built and measured on **one machine, ours**. The game executable is never modified; every change is in the layer source and the portable launcher.

## Our machine and settings

| | |
|---|---|
| OS | Windows 11 Education |
| CPU | Intel Core i5-10500 @ 3.10 GHz |
| RAM | 16 GB |
| GPU | NVIDIA GeForce RTX 5060, 8 GB VRAM, driver 32.0.16.1714 |
| Game | Xbox Series build **v1.0.2.1** (our own dump, `E:\GTA6.Xbox.v1.0.2.1-PersonalDump`) |
| Profile | **Series S**, DLSS **Quality**, 720-line scene → **1920×1080** output |
| Frame generation | **Off** by default (F1 menu can turn it on) |
| Ray tracing | **Off** (an estimate stands in for indirect light and reflections) |
| Frame cap | Uncapped |
| Home | `E:\victory` — cache, saves, logs, NVIDIA files and screenshots; nothing game-related on C: |

> This repository contains **no game files, code or assets**. You need your own legally obtained copy of the title.

## Quick start

Put `victory.exe` and `victory-play.cmd` in the folder with **your own** `game_scarlett_master.exe`, then:

```cmd
victory-play.cmd
```

- **F1** — settings menu (DLSS, frame generation, cap, profile, saved to `E:\victory\victory-settings.txt`).
- **F3** — stats panel (fps, frame ms and graph, GPU busy, submit, VRAM).
- Add `Enter` to `E:\victory\keys.txt` to auto-start past the title screen.
- Close the game window to stop. Every run writes a log to `E:\victory\logs`.

To build from source: Rust + Visual Studio Build Tools ("Desktop development with C++"), then `cargo build --release -p victory` from the repo. The first start fetches NVIDIA's DLSS files (NVIDIA's own, not included).

## What we optimized

Every item below was validated with matched 5-minute A/B runs, draw-bucket comparisons and game-window screenshots every 45 seconds. All are **on by default** in `victory-play.cmd`; each has an off word for A/B.

### CPU / copy / memory (locked defaults)

| Switch | What it does |
|---|---|
| `VICTORY_MAP_RUNS=1` | Multi-thread shader-write map runs |
| `VICTORY_WIDE_MERGE=1` | Wider merge of write ranges |
| `VICTORY_JOIN_PARTS=16` | Join up to 16 parts per submission (back off: `nojoinparts`) |
| `VICTORY_JOIN_LISTS=128` | Join up to 128 lists per submission (back off: `nojoinlists`) |
| `VICTORY_REFUSED_KEEP=1` | Upstream #2834 refused-range cache — refused kernel asks **65.5 → 19.6/frame**, refused time **2.57 → 0.40 ms**; matched median **6.3 → 6.8 fps**, >200 ms windows **32.7% → 13.2%** |
| `VICTORY_CARD_BUFFERS_MIN_KB=1024` | Larger minimum card-buffer size |
| `VICTORY_COPY_BESIDE=1` | Title memcpy/memset writes beside the guards |
| `VICTORY_STORE_BESIDE=1` | Faulting stores done beside the guards |

Also in: upstream **#2971** coalesced written page parts (same ranges, far fewer splits) and a prefix-max index for asked-ahead write-watch ranges.

### GPU work (fidelity-neutral, verified)

- **G1 — GPU read-only clipping** (`VICTORY_GPU_RO_SKIP`, on). Clips GPU-read-only `PAGE_GRAPHICS_*` sub-ranges out of shader UAV write declarations. `VICTORY_GPU_RO_CHECK` verified **zero violations** with clean screenshots. About **900 MB/frame** of false dirty work removed; GPU time in 10k+ draw scenes **~60 → ~15 ms**.
- **G3 — narrow barriers** (`VICTORY_NARROW_BARRIERS=groups`, on). Narrows ~1,000 enhanced-group barriers/frame instead of issuing global ones. `nonarrow` turns it off; sub-modes `place`, `groups`, `legacy`, `sync` are available as opt-in words.

### Measured result

| Scene | Before G1/G3 | After |
|---|---:|---:|
| Populated, 6–10k draws (mean) | 8.23 fps | **11.06 fps** |
| Overall mean | 8.78 fps | **9.60 fps** |
| Overall median | 9.80 fps | **10.60 fps** |

Screenshots: `E:\victory\screens\<tag>`. Comparison tools live in `tools/` (`stutter_compare.py`, `settled_compare.py`, `timeline.py`, `log_compare.py`).

### Measured and rejected — kept as opt-in words only

`landskip`, `cardstep1`, `texkeep0`, `constants`, `join256`, `slot512`, `targets1536`, and an LTO/native-CPU build (all neutral or worse). `G2` (`THIN_COALESCE`) and upstream #2814/#2530/#2604/#2509 are blocked by missing prerequisites in this tree.

## Known limits

- **No ray tracing.** Enabling it is slow and breaks the picture here.
- **Hard ceiling in the heaviest scenes.** Above ~10k draws the title's own CPU work (~50–65 ms/frame preparing, ~15 ms copying back) dominates; those frames still run around 7–8 fps. The 10–15 fps target is met in populated scenes and on the overall median, not in the very heaviest ones.
- This build patches a **2560×1440** output for the Series X profile. For a literal 1920×1080 window, `VICTORY_WINDOW_MAX=1920x1080` plus windowed mode scales the 1440p image down; it is not a native 1080p render target.
- The first run of a new build stutters while shaders compile; prewarm with `victory.exe warm --used`.

## Details

- [docs/CHINESEMAXXING.md](docs/CHINESEMAXXING.md) — full change log, tuning history and analysis-tool list.
- [docs/findings.md](docs/findings.md) — measurements behind the choices.
- [docs/README-foxhound.md](docs/README-foxhound.md) — the base layer's own notes.
- [docs/analysis/](docs/analysis/) — scope, patch sites and fork comparison.

## Credits

Built on [trustno1-coder/VIctory-NVIDIA](https://github.com/trustno1-coder/VIctory-NVIDIA) (itself based on foxhound and [Marvisak/VIctory](https://github.com/Marvisak/VIctory)); the G1/G3 ports come from upstream trustno1 commits. Everything listed under "What we optimized" is our own measured work on this machine.

## License

GPL-3.0-or-later, as the upstream projects. See [LICENSE](LICENSE) and [docs/asset-policy.md](docs/asset-policy.md).
