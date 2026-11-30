# Vulkan engine: handoff and UMA design

**Status:** design, decided and written down 2026-11-30, before code.
**Provenance:** every claim here comes from our own tree
(`crates/victory-hle/src/modules/d3d12x.rs`, `crates/victory-gpu/src/device.rs`)
or from the title's PE import table, read with REA. Nothing is assumed.

## 1. What the title actually calls

The title's import table (REA `inspect_pe_imports`, verified against the
file at sha256 `e95020b2fa4a721db3df59fdecf75621730ac559d8835252f6c3b658d5a08993`)
contains **67 DLLs**, and among them:

```
d3d12_xs.dll        D3D12ConfigureVirtualMemoryX
                    D3D12SerializeVersionedRootSignature
                    D3D12XboxCreateDevice
```

`d3d12.dll` is **not** imported. `d3d12_xs.dll` is not present on disk either
— the loader makes it a host-provided module
(`apps/victory/src/run.rs`: `!["KERNEL32.dll", "d3d12_xs.dll"]` are the two
modules the host supplies instead of the title's own).

**Consequence, and it is the whole design:** the title never speaks D3D12. It
speaks the *Xbox Series X* D3D12 shim. Every one of its graphics calls is one
of those three entry points plus a COM vtable behind them. So a Vulkan
back end is not "replacing a D3D12 layer" — it is "implementing the three
exports differently".

## 2. The three handoff points

| Export | Our function today | What a Vulkan back end would put there |
|---|---|---|
| `D3D12XboxCreateDevice` | `victory-hle::modules::d3d12x::create_device` → `victory_gpu::device::create` | returns a device object whose **vtable is Vulkan-backed** |
| `D3D12ConfigureVirtualMemoryX` | `victory_gpu::device::configure_virtual_memory` | unchanged: it happens before any graphics and only names reservations |
| `D3D12Serialize{Versioned}RootSignature` | `victory_gpu::root::{serialize, serialize_versioned}` | translate the root signature into the engine's `vk::DescriptorSetLayout` + push constants |

The object the title gets back is a COM object. `device::create` ends with
`object::answer(object::DEVICE, iid, Some(device()), out)` — the title is
handed a vtable and calls through it (`ID3D12Device12`), and every method on
that vtable is one of *our* functions. That is the seam.

**So the rewrite is: keep the seam, re-implement the vtable.** The title's
call sites do not move. The device creation call site does not move. The
root-signature call site does not move. What changes is everything behind
`vtable → vk::*`.

## 3. Chosen architecture: vtable stays D3D12-shaped, back end becomes Vulkan

The design I am following, which is the one the existing layer already
embodies:

```
   title code  ──►  D3D12XboxCreateDevice  ──►  our COM object
                                                │ vtable, D3D12 ABI
                                                ▼
                                       victory-vulkan engine
                                                │
                                                ▼
                                          Vulkan
```

Reasoning, and why not the alternatives:

- **Not "translate D3D12 command lists to Vulkan at replay time."** That is
  what `victory-rhi`'s Layer 2 does and what our `victory-rhi-analysis.md`
  records as a white-frame regression risk: at the bright prison-yard cut the
  picture stayed white for ~430 frames. It is also the single largest and
  least reversible piece of work in the tree.
- **Not "present the title's D3D12 frames through Vulkan".** We would still
  own a D3D12 device, so nothing is rewritten.
- **Chosen: intercept at the vtable, one method family at a time.** The
  method families the title exercises, in order of how much frame time they
  account for (from our own play logs), are below. This is incremental, each
  family is independently testable, and any single family can be reverted by
  falling back to D3D12 for it.

### 3.1 Method families, in cost order

| Family | vtable entry | Frame cost today | Notes |
|---|---|---|---|
| draws | `DrawInstanced`, `DrawIndexedInstanced`, `ExecuteIndirect` | the 2k–10k draws/frame calls | largest |
| copies | `CopyBufferRegion`, `CopyResource`, `CopyTextureRegion` | ~20 ms/frame preparing | G1 already cuts the dirty part |
| barriers | `ResourceBarrier` | G3 already narrows these | — |
| descriptors | `CreateShaderResourceView` etc. + `CopyDescriptors*` | ~4,300 SRVs + 2,100 CBVs built per frame | the descriptor notification research targets this |
| resources | `CreateCommittedResource`, `CreatePlacedResource` | — | must follow the UMA decision |

## 4. UMA bypass: the decision, with both paths

The title's memory path, from `D3D12ConfigureVirtualMemoryX` and the xmem
module, is: the title allocates in *its own* address space, the layer maps
those physical pages, and the layer's shader writes are detected by
write-watching the title's pages (`victory-gpu/src/watch.rs`, `shadow.rs`).

Two ways the engine can read the title's resources:

**Path A — mapped alias (`VICTORY_SOFT_VIEWS=copies`, the current one).**
The layer keeps a host copy of the title's resource bytes and feeds the card
from that. Costs one comparison per range per frame, which is the
`copies in card memory` bucket.

**Path B — direct device reads through the layer's own heaps.** The layer
reads the title's pages on the CPU and uploads them once, with no
write-watch and no shadow. Costs a copy per changed page, but no page
protection and no per-frame re-hash of unchanged pages.

**Decision: try both, behind one switch, measure on the same route.** Concretely
`VICTORY_UMA_PATH=A` keeps the current behaviour, `=B` reads through the
device heaps. `=B` is not implementable as a one-line switch — the shadow has
to be bypassed and `release_source`/`CopyBufferRegion` destinations have to
be routed to the device heaps — so the plan is:

1. implement `=B` in the Vulkan engine's resource path only, so the D3D12
   back end is untouched while `=B` is measured;
2. if `=B` wins on the waterfront route, port the resource path to Vulkan
   and keep `=A` reachable;
3. if `=A` wins, stop there and say so.

This is the only honest way to answer the question: both get built, one gets
measured, the loser is not kept.

## 5. What "boots and loads the world" needs, minimum

The smallest set that turns the engine from "renders its own quad" into
"renders the title's frame":

1. **A device whose vtable we own** — exists (`device::create`), but it
   currently answers a *D3D12* device. Needs an engine-backed device object.
2. **A command queue and command list** — the title records into
   `ID3D12GraphicsCommandList`; each method has to become Vulkan work.
3. **Resource creation** — `CreateCommittedResource` has to become a
   `vk::Image`/`vk::Buffer` plus the staging path `memory::Allocator`
   already has.
4. **Root signatures** — `D3D12SerializeRootSignature` into the pipeline
   layout plus the descriptor layout `descriptor.rs` already builds.
5. **Shaders** — the title's Xbox shaders are already translated to
   DXIL/SPIR-V-ish by `shader_cache`; a Vulkan pipeline needs SPIR-V, so
   this is a translation of the already-translated output, not from scratch.
6. **Present** — the title presents through `IDXGISwapChain` on the device;
   our engine's `swapchain::Chain` is where that lands.

Steps 1 and 2 are the load-bearing ones; nothing renders before they exist.

## 6. Honest scope

This document is a decision, not a result. It commits to: the seam, the
method-family order, and trying both UMA paths. It does not claim the game
runs. The gap between "renders a gradient quad" and "rends the title's
frame" is items 1–6 above, and item 2 alone is a per-method translation of
a real COM interface. That work is not done.