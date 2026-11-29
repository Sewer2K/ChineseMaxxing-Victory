# ReVIctoryN vs NVIDIA fork: RAM/CPU work worth taking, and what not to take

Source evidence: `E:\ReVIctoryN` and `E:\VIctory-NVIDIA-main`; switch lists in
`E:\victory\analysis\_rev_env.txt` / `_nv_env.txt`; ReV docs cited in 01.
Histories have no merge base, so this is a module/feature comparison, not a
cherry-pick list.

## Measured switch inventory

* 390 `VICTORY_*` switches in both forks.
* 118 NVIDIA-only (mainly Streamline/DLSS, `VICTORY_MENU_*`, NVIDIA-specific
  workarounds).
* 300 ReVIctoryN-only. Memory/CPU/streaming-relevant entries include:

  `VICTORY_SOFT_PAGES` (+ 12 `VICTORY_SOFT_*`),
  `VICTORY_TITLE_STREAM_RING`, `VICTORY_TITLE_TEX_JOB_CAPS`,
  `VICTORY_TITLE_PUMP_POLL/RETIRE/WAIT_US/WHY`, `VICTORY_TITLE_POLL_MID`,
  `VICTORY_TITLE_SUBMIT_MERGE`, `VICTORY_TITLE_STREAM_PROBE`,
  `VICTORY_VRAM_POLICY/LEDGER/OTHERS/PRIORITY/GAP/TARGET_PERCENT`,
  `VICTORY_EVICT_FOR_ROOM`, `VICTORY_TRIM_IDLE`, `VICTORY_WINDOW_IDLE_S`,
  `VICTORY_ROOM_HOLES`, `VICTORY_SMALL_ASKS_ROOM`,
  `VICTORY_JOIN_BARRIERS`, `VICTORY_PRECISE_BARRIERS`,
  `VICTORY_ASYNC_ALIAS`, `VICTORY_SUBMIT_PREP*`, `VICTORY_JOIN_SEND`,
  `VICTORY_SEND_STAGE`, `VICTORY_HEAP_TEXTURES_*`.

## Module presence (file-exists check)

| Module | ReVIctoryN | NVIDIA fork | Comment |
|---|---|---|---|
| `victory-loader/src/stream_limits.rs` | yes | no | Runtime title patches for ring, caps, level pool |
| `victory-loader/src/stream_pump.rs` | yes | no | Pump/ring polling |
| `victory-hle/src/title_pump.rs` | yes | no | Title-side streaming pump |
| `victory-hle/src/title_stream.rs` | yes | no | Streaming probe |
| `victory-gpu/src/host/rec.rs` | yes | no | Join barriers |
| `victory-gpu/src/host/prep.rs` | yes | no | Submit preparation |
| `victory-gpu/src/list/groups.rs` | yes | no | Precise barriers |
| `victory-gpu/src/soft.rs`, `xmem/soft.rs` | yes | no | Software page table; big rework |
| `victory-gpu/src/vram.rs`, `ledger.rs` | yes | no | VRAM policy/eviction/accounting |
| `victory-gpu/src/queue/behind.rs` | yes | yes | Already shared |

## What is useful for RAM/CPU on this PC

1. **Title-side streaming patches (highest value, picture-neutral).** The ring
   and job caps are already verified byte-for-byte in 02. They make the title
   itself use more of the streaming bandwidth it already has, rather than
   making the layer mirror more. This is the first experiment.
2. **Streaming pump/order fixes (`title_pump.rs`, `stream_pump.rs`,
   `VICTORY_DSTORAGE_ORDER=oldest`, `VICTORY_DSTORAGE_WAKE=one`).** These fight
   the case where reads finish but the title notices them late; ReV's fifth
   pass found the DirectStorage workers idle while 33–53 of 64 job lists
   waited. Port only the pump/poll/order logic, not the AMD defaults.
3. **VRAM policy and trimming (`vram.rs`, `ledger.rs`, `VICTORY_TRIM_IDLE`,
   `VICTORY_WINDOW_IDLE_S`).** On 16 GB, the important part is not raw speed but
   deciding which host copies to drop first. The NVIDIA fork already has some
   memory-stack knobs (`VICTORY_SLOT_EVICT`, `VICTORY_ALLOCATOR_TRIM`,
   `VICTORY_BUDGET_PACK` from `play-foxhound.ps1`), but not the full ledger or
   policy.
4. **Barrier/submit work (`host/rec.rs`, `host/prep.rs`, `list/groups.rs`).**
   These improve CPU submit time, but interact with D3D12 command recording and
   need careful validation; medium/high risk. Do after the memory experiments.

## What not to take blindly

* **Soft page table (`VICTORY_SOFT_PAGES`).** It is a coherent design for the
  unified-memory contract, not an AMD hack, but it changes the whole streaming
  path and ran badly on this RTX 5060. It needs its own controlled experiment.
* **NVIDIA's Streamline/DLSS is not in ReV.** Do not replace it with FSR when
  porting code; the NVIDIA fork's `streamline.rs` and menu/DLSS settings must
  stay.
* **ReV's launcher defaults (`-Fast -Stream -SoftPages`, FSR) are not ours.**
  Keep Series S, DLSS Quality, 720->1080, no frame generation.
* **Shader “native” conversion.** All 26,180 title programs translate and
  validate (ReV `docs/shader-status.md`). Windows drivers do not accept raw
  console shader code; this is not the memory fix.

## Current recommendation order

1. Title `stream-ring` executable patch (01/02), measure commit/RAM/fps/p90.
2. `tex-caps-x2` only if the ring patch does not drain the 64 job lists.
3. `series-s-pool-3g` only if VRAM/host-copy pressure remains and a screenshot
   check confirms textures stay correct.
4. Port the small streaming pump/order code from ReV into the NVIDIA fork;
   validate that DLSS/Streamline is unaffected.
5. Consider barrier/submit ports only after 1–4 are settled.
