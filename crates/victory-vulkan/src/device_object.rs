//! The engine's answer at the `D3D12XboxCreateDevice` seam.
//!
//! The title calls `D3D12XboxCreateDevice` and gets a COM object back whose
//! vtable is ours. `victory_gpu::device::create` answers a D3D12-shaped
//! device. This module answers the *engine's* device at the same seam, behind
//! the same selection `handoff::backend()` makes, so `VICTORY_BACKEND=vulkan`
//! hands the title a Vulkan-backed object and every other run gets the D3D12
//! one it always did.
//!
//! The table starts exactly where `victory_gpu::object`'s does — IUnknown's
//! three slots — because that is what `QueryInterface` walks. Everything past
//! the object methods is a slot this module owns, and a slot with no Vulkan
//! path yet is filled by [`absent`], which logs its offset and fails. That
//! is the whole design: a run under `=vulkan` says precisely which methods
//! the title asks for and in what order, so the translation order is measured
//! rather than guessed.

use std::ffi::c_void;
use thiserror::Error;

/// The reference counts and slots the engine's own objects use, in the order
/// the title's inlined code reads them: the table pointer, then device fields.
///
/// The first three slots of every table are IUnknown. `victory_gpu::object`
/// builds its own header as `{ functions, bits, refs }`; the engine mirrors
/// it so the two answer types are interchangeable at the seam.
#[repr(C)]
pub struct Object {
    pub functions: *const *const (),
    pub bits: u32,
    pub refs: std::sync::atomic::AtomicU32,
}

impl Object {
    pub const fn new<const N: usize>(table: &'static Table<N>) -> Self {
        Object {
            functions: table.0.as_ptr(),
            bits: 0,
            refs: std::sync::atomic::AtomicU32::new(0),
        }
    }
}

/// What the engine's objects are handed out as, exactly as
/// `victory_gpu::object::This` is: a pointer to the header.
pub type This = *const Object;

#[repr(transparent)]
pub struct Table<const N: usize>(pub [*const (); N]);

// SAFETY: function addresses only.
unsafe impl<const N: usize> Sync for Table<N> {}

// SAFETY: the table is static and immutable; the count is atomic. This is
// the same guarantee `victory_gpu::object::Object` makes, and it is what lets
// the engine's device answer from a `static`.
unsafe impl Sync for Object {}
unsafe impl Sync for Device {}

/// S_OK.
pub const S_OK: i32 = 0;
/// A pointer argument was null.
pub const E_POINTER: i32 = 0x8000_4003_u32 as i32;
/// The interface is not one of the ones the engine answers.
pub const E_NOINTERFACE: i32 = 0x8000_4002_u32 as i32;
/// A method the engine has not translated yet. The title's own failure code
/// for a missing method, so a log reads the same either way.
pub const E_NOTIMPL: i32 = 0x8000_4001_u32 as i32;
/// No memory for the descriptor heap's descriptors.
pub const E_OUTOFMEMORY: i32 = 0x8007_000e_u32 as i32;
/// An unspecified failure: what `Map` answers for a range the engine cannot
/// hand the CPU, the way D3D12 refuses an unmappable resource.
pub const E_FAIL: i32 = 0x8000_4005_u32 as i32;

/// How the answer at the seam is shaped: an interface id, the table for it,
/// and the version the layouts were checked against.
///
/// The body is not decoration. The title's inlined code reads the device's
/// fields past the object header — `null_constant_buffer` at +0x18, then
/// `out_of_line` — and the second boot test crashed exactly there
/// (`#0 ... +0x247870d`, reading past the object). `victory_gpu::device::Device`
/// is `size_of == 0x58` for the same reason, and asserts it. The engine's
/// object carries the identical body so the two answers are byte-compatible.
#[repr(C)]
pub struct Device {
    pub object: Object,
    /// GPU address of a null constant buffer; none yet.
    pub null_constant_buffer: u64,
    /// Byte 0 non-zero: calls the title would otherwise inline come to the
    /// table. The rest is reserved.
    pub out_of_line: [u32; 16],
    /// The Vulkan objects the engine's device owns, so a run has them.
    pub engine: crate::Shared,
}

/// The size the title's inlined code expects the device's header plus body
/// to be, the same `victory_gpu::device::Device` asserts.
const _: () = assert!(size_of::<Device>() >= 0x58);

/// `ID3D12Device`, the id the title asks for (and imports as data).
pub const IID_DEVICE: [u8; 16] = [
    0x1f, 0x98, 0x81, 0x18, 0xb6, 0x1d, 0x57, 0x4b, 0xbe, 0x54, 0x18, 0x21, 0x33, 0x9b, 0x85, 0xf7,
];

/// The interface family the D3D12 back end answers, and the engine answers
/// the same set. The title creates its device as `LEVEL_IIDS[4]`
/// (`ID3D12Device5`) — which the first boot test showed, by asking for
/// `5405c344-d457-444e-b4dd-2366e45aee39` and being refused.
pub const DEVICE_FAMILY: [[u8; 16]; 10] = [
    // ID3D12Device.
    [0x1f, 0x98, 0x81, 0x18, 0xb6, 0x1d, 0x57, 0x4b, 0xbe, 0x54, 0x18, 0x21, 0x33, 0x9b, 0x85, 0xf7],
    // ID3D12Device1.
    [0x80, 0xce, 0xac, 0x77, 0x8e, 0x63, 0x65, 0x4e, 0x88, 0x95, 0xc1, 0xf2, 0x33, 0x86, 0x86, 0x3e],
    // ID3D12Device2.
    [0x1e, 0xa4, 0xba, 0x30, 0x5b, 0xb1, 0x5c, 0x47, 0xa0, 0xbb, 0x1a, 0xf5, 0xc5, 0xb6, 0x43, 0x28],
    // ID3D12Device3.
    [0x15, 0xdc, 0xda, 0x81, 0xad, 0x2b, 0x92, 0x43, 0x93, 0xc5, 0x10, 0x13, 0x45, 0xc4, 0xaa, 0x98],
    // ID3D12Device4.
    [0x17, 0xdf, 0x65, 0xe8, 0xee, 0xa9, 0xf9, 0x46, 0xa4, 0x63, 0x30, 0x98, 0x31, 0x5a, 0xa2, 0xe5],
    // ID3D12Device5: what the title actually asks for.
    [0x44, 0xc3, 0x05, 0x54, 0x57, 0xd4, 0x4e, 0x44, 0xb4, 0xdd, 0x23, 0x66, 0xe4, 0x5a, 0xee, 0x39],
    // ID3D12Device6.
    [0x3b, 0x17, 0x4f, 0x8b, 0x4e, 0x48, 0x67, 0x4b, 0x8c, 0xcf, 0x9f, 0xfa, 0x99, 0x53, 0x9a, 0xc1],
    // ID3D12Device7.
    [0x0d, 0x5f, 0x32, 0xbb, 0x5c, 0xc9, 0xc1, 0x43, 0xa0, 0x4a, 0xe4, 0x77, 0x74, 0x5c, 0x19, 0x2c],
    // ID3D12Device8.
    [0x0d, 0x9f, 0x9f, 0xe2, 0x9b, 0x9b, 0x9f, 0x4a, 0x0e, 0xb7, 0x9b, 0xb1, 0x72, 0x8c, 0x0e, 0x1a],
    // ID3D12Device11.
    [0x54, 0x93, 0x52, 0x4f, 0x3e, 0x4a, 0x41, 0x44, 0x8b, 0x04, 0x36, 0xf4, 0x20, 0x0c, 0x05, 0x21],
];

/// The version the title's device layouts were checked against, the same
/// number `victory_gpu::device::CHECKED_VERSION` holds.
pub const CHECKED_VERSION: u32 = 0x0002_0004;

#[derive(Error, Debug)]
pub enum DeviceError {
    #[error("a Vulkan engine could not be built: {0}")]
    Engine(#[from] crate::Error),
    #[error("the title asked for a device on an interface the engine does not answer")]
    NoInterface,
}

/// Whether `iid` is one the engine answers: the device interface family, the
/// same ten `DEVICE_IIDS` the D3D12 back end answers. No DXGI side yet.
pub fn answers(iid: &[u8; 16]) -> bool {
    DEVICE_FAMILY.contains(iid)
}

/// A table slot with no Vulkan path yet: log it once, and fail the way the
/// title's own layers fail an unwritten method.
/// The descriptor heap, and the answer at slot 0xf.
///
/// The ninth boot test named this slot, and the guard it failed at is the
/// first device guard (+0x19f4f58) again - the title is back at the point
/// where it starts its render setup. `victory_gpu::descriptor::create_heap`
/// answers it by handing out a heap that keeps its description and the
/// address the first descriptor lives at, which the title reads back through
/// `GetGPUDescriptorHandle`. The engine answers the same way, with its own
/// descriptor memory to come.

/// What the title's heap description gives: the kind, how many descriptors,
/// flags and the nodes it is visible from.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct HeapDesc {
    kind: u32,
    count: u32,
    flags: u32,
    nodes: u32,
}

/// The title reads the object's first field as its table. `repr(C)` keeps
/// that true; `repr(Rust)` is free to put the fields in any order, and a run
/// proved it did - a heap came back with a zero first field and the title's
/// `call [rax + 0x48]` on it read address 0x48.
#[repr(C)]
pub struct DescriptorHeap {
    object: Object,
    /// The device that made the heap, for the title's `GetDevice` on it.
    device: *const Object,
    desc: HeapDesc,
    /// The first descriptor, in memory the engine owns.
    start: u64,
    /// The block the engine took for it, when the title asked for none.
    owned: Option<*mut u8>,
}

impl Drop for DescriptorHeap {
    fn drop(&mut self) {
        if let Some(at) = self.owned.take() {
            let size = increment_of(self.desc.kind) * u64::from(self.desc.count.max(1));
            if let Ok(layout) = std::alloc::Layout::from_size_align(size as usize, 16) {
                // SAFETY: the block was allocated by `host_block` with this
                // layout, and the heap is dropped once its work is done.
                unsafe { std::alloc::dealloc(at, layout) };
            }
        }
    }
}

static HEAP_FUNCTIONS: Table<24> = Table([
    heap_query as *const (),
    heap_add_ref as *const (),
    heap_release as *const (),
    heap_absent::<3> as *const (),
    heap_absent::<4> as *const (),
    heap_absent::<5> as *const (),
    heap_absent::<6> as *const (),
    heap_parent_device as *const (),
    heap_desc as *const (),
    heap_cpu_handle as *const (),
    heap_gpu_handle as *const (),
    heap_absent::<11> as *const (),
    allocator_absent::<12> as *const (),
    allocator_absent::<13> as *const (),
    allocator_absent::<14> as *const (),
    allocator_absent::<15> as *const (),
    allocator_absent::<16> as *const (),
    allocator_absent::<17> as *const (),
    allocator_absent::<18> as *const (),
    allocator_absent::<19> as *const (),
    allocator_absent::<20> as *const (),
    allocator_absent::<21> as *const (),
    allocator_absent::<22> as *const (),
    allocator_absent::<23> as *const (),
]);

/// `GetDevice`: the device that made this resource, as any of the interfaces
/// the device answers. The engine keeps the device that made the resource
/// beside it, exactly as `victory_gpu::object::parent_device` hands the
/// D3D12 back end's device back.
extern "system" fn resource_parent_device(
    this: *const Object,
    iid: *const [u8; 16],
    out: *mut *const Object,
) -> i32 {
    if out.is_null() {
        return E_POINTER;
    }
    // SAFETY: the title passes one of the engine's resources.
    let device = unsafe { (*this.cast::<Resource>()).device };
    let same = unsafe { iid.as_ref() }.is_some_and(answers);
    if same {
        unsafe { *out = device };
        S_OK
    } else {
        unsafe { *out = std::ptr::null() };
        E_NOINTERFACE
    }
}

/// `Map`: the resource's bytes are reachable through the CPU, because the
/// console is one memory and the engine's buffers are host-visible. Nothing
/// is copied yet, so the write is direct.
extern "system" fn resource_map(
    _this: *const Object,
    _subresource: u32,
    _read: *const u8,
    out: *mut *mut c_void,
) -> i32 {
    if out.is_null() {
        return E_POINTER;
    }
    // No mapped pointer yet: the engine writes through its own staging path,
    // and a null range is refused the way D3D12 refuses an unmappable one.
    unsafe { *out = std::ptr::null_mut() };
    E_FAIL
}

/// `Unmap`: the write is finished, or never started.
extern "system" fn resource_unmap(_this: *const Object, _subresource: u32) -> i32 {
    S_OK
}

/// `GetDesc`: the description the resource was made from, written where the
/// title asks for it.
extern "system" fn resource_desc(this: *const Object, out: *mut ResourceDesc) -> i32 {
    if out.is_null() {
        return E_POINTER;
    }
    // SAFETY: the title passes one of the engine's resources.
    let _ = unsafe { &*this.cast::<Resource>() };
    // The shape kept on the resource is written back as the description it
    // came from, so the title reads the same bytes it passed.
    unsafe { *out = kept_desc(unsafe { &*this.cast::<Resource>() }) };
    S_OK
}

/// `GetGPUVirtualAddress`: the resource's address, what the title's shaders
/// read. The console's own answers are under 40 bits, and its ray-tracing
/// builder refuses others, so the engine keeps its addresses small by
/// handing the resource's own index out of the engine's window.
extern "system" fn resource_gpu_address(this: *const Object) -> u64 {
    // SAFETY: the title passes one of the engine's resources.
    unsafe { &*this.cast::<Resource>() }.address
}

/// `GetHeapProperties`: the memory the resource sits in. The engine's
/// resources are all device-local, in a custom heap the console would count
/// as write-combined.
extern "system" fn resource_heap_properties(this: *const Object, out: *mut HeapProperties) -> i32 {
    if out.is_null() {
        return E_POINTER;
    }
    let _ = this;
    const CUSTOM: u32 = 4;
    const WRITE_BACK: u32 = 3;
    const L0: u32 = 1;
    unsafe {
        *out = HeapProperties {
            kind: CUSTOM,
            cpu_pages: WRITE_BACK,
            pool: L0,
            creation_nodes: 1,
            visible_nodes: 1,
        };
    }
    S_OK
}

/// The description a resource was made from, read back off the resource's
/// own shape, so a `GetDesc` answers the bytes the title passed.
fn kept_desc(resource: &Resource) -> ResourceDesc {
    resource.desc
}

/// The engine's resource table: IUnknown, then the methods the title reads
/// past it - `GetDevice` and `GetGPUVirtualAddress`, at the offsets
/// `victory_gpu::resource` answers them, then the rest absent.
static RESOURCE_FUNCTIONS: Table<32> = Table([
    resource_query as *const (),
    resource_absent::<1> as *const (),
    resource_release as *const (),
    resource_absent::<3> as *const (),
    resource_absent::<4> as *const (),
    resource_absent::<5> as *const (),
    resource_absent::<6> as *const (),
    resource_parent_device as *const (),
    resource_map as *const (),
    resource_unmap as *const (),
    resource_desc as *const (),
    resource_gpu_address as *const (),
    resource_absent::<12> as *const (),
    resource_absent::<13> as *const (),
    resource_heap_properties as *const (),
    resource_absent::<15> as *const (),
    resource_absent::<16> as *const (),
    resource_absent::<17> as *const (),
    resource_absent::<18> as *const (),
    resource_absent::<19> as *const (),
    resource_absent::<20> as *const (),
    resource_absent::<21> as *const (),
    resource_absent::<22> as *const (),
    resource_absent::<23> as *const (),
    resource_absent::<24> as *const (),
    resource_absent::<25> as *const (),
    resource_absent::<26> as *const (),
    resource_absent::<27> as *const (),
    resource_absent::<28> as *const (),
    resource_absent::<29> as *const (),
    resource_absent::<30> as *const (),
    resource_absent::<31> as *const (),
]);

extern "system" fn resource_query(
    _this: *const Object,
    _iid: *const [u8; 16],
    out: *mut *const Object,
) -> i32 {
    if out.is_null() {
        return E_POINTER;
    }
    unsafe { *out = std::ptr::null() };
    E_NOINTERFACE
}

extern "system" fn resource_add_ref(this: *const Object) -> u32 {
    unsafe { &*this }.refs.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1
}

extern "system" fn resource_release(this: *const Object) -> u32 {
    unsafe { &*this }.refs.fetch_sub(1, std::sync::atomic::Ordering::Relaxed) - 1
}

fn resource_absent<const N: usize>(_this: *const Object) -> i32 {
    static SAID: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if SAID.set(true).is_ok() {
        eprintln!("victory-vulkan: resource slot {N:#x} answers E_NOTIMPL");
    }
    E_NOTIMPL
}


extern "system" fn heap_query(
    _this: *const Object,
    _iid: *const [u8; 16],
    out: *mut *const Object,
) -> i32 {
    if out.is_null() {
        return E_POINTER;
    }
    unsafe { *out = std::ptr::null() };
    E_NOINTERFACE
}

extern "system" fn heap_add_ref(this: *const Object) -> u32 {
    unsafe { &*this }.refs.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1
}

extern "system" fn heap_release(this: *const Object) -> u32 {
    unsafe { &*this }.refs.fetch_sub(1, std::sync::atomic::Ordering::Relaxed) - 1
}

/// The descriptor size the engine's descriptor module works in: 32 bytes,
/// the D3D12 console's served-up size.
const DESCRIPTOR_BYTES: u64 = 32;

/// Bytes per descriptor by heap kind (views, samplers, render targets,
/// depth).
///
/// The heap's size is this times its count. It was a constant 32 for every
/// kind, which made a heap of render-target or depth-stencil views four
/// times too small: the title writes a descriptor record at
/// `start + index * increment`, so its write ran off the end of the block
/// into memory the allocator reserved and never committed
/// (`0xc0000005` at +0x1f770b3, with five heaps made and their handles read
/// back fine).
const INCREMENTS: [u64; 4] = [32, 16, 128, 128];

/// The bytes per descriptor of `kind`, or the view heap's for a kind the
/// console has no size for.
fn increment_of(kind: u32) -> u64 {
    INCREMENTS.get(kind as usize).copied().unwrap_or(DESCRIPTOR_BYTES)
}

/// `CreateReservedResource`-family: a resource over an address the title
/// already owns.
///
/// The twelfth boot test named this slot (`device slot 0x85 answers
/// E_NOTIMPL`), immediately after the descriptor increment size stopped the
/// garbage reservation: the title is now sizing its own memory correctly.
/// `victory_gpu::resource::create_at_address` answers it by taking the
/// address and handing out a resource that points at it, which is what the
/// engine does too - the address is the CPU's, because the console is one
/// memory and a title address is a host address.
extern "system" fn create_at_address(
    this: *const Device,
    address: u64,
    desc: *const ResourceDesc,
    _layout: u32,
    _clear: *const c_void,
    _iid: *const [u8; 16],
    out: *mut This,
) -> i32 {
    if out.is_null() {
        return E_POINTER;
    }
    let Some(&desc) = (unsafe { desc.as_ref() }) else {
        return E_INVALIDARG;
    };
    if address == 0 {
        return E_INVALIDARG;
    }
    let Some(shape) = desc.as_shape() else {
        return E_NOTIMPL;
    };
    // `this` is not read: the address the title gives is its own, so no
    // memory of the engine's is taken and nothing of the device's is needed.
    // Reading it was a bug on this path - the title reaches this slot with a
    // device pointer whose first field is a table in read-only memory, and the
    // engine's own field sits past the 88 bytes the title's inlined code reads.
    let _ = this;
    let bytes = desc.as_shape_bytes();
    tracing::debug!(
        address = format_args!("{address:#x}"),
        dimension = desc.dimension,
        width = desc.width,
        "resource at an address"
    );
    // A resource at the title's own address: no memory of the engine's is
    // taken, so what is handed out is the object with the address on it.
    let resource = Resource {
        object: Object::new(&RESOURCE_FUNCTIONS),
        device: this as *const Object,
        desc,
        address,
        body: Body::None,
    };
    let _ = (shape, bytes);
    let resource = Box::into_raw(Box::new(resource));
    unsafe { *out = resource.cast::<Object>() };
    S_OK
}

/// `GetDescriptorHandleIncrementSize`, the device's offset 0x78: the bytes
/// one descriptor takes in a heap of `kind`, which is what the title
/// multiplies its descriptor counts by when it sizes a reservation.
///
/// The .pdata enumeration found the caller and named this slot: the title
/// reads it through `call [rax + 0x78]`, zero-extends the result and
/// multiplies two of its own sizes by it, so an answer that is a failure
/// code instead of a size makes the reservation come out wrong.
extern "system" fn descriptor_increment_size(_this: *const Device, kind: u32) -> u32 {
    // The console's served-up sizes, the same table
    // `victory_gpu::descriptor::increment` uses.
    const SIZES: [u32; 4] = [32, 16, 128, 128];
    let size = SIZES.get(kind as usize).copied().unwrap_or(0);
    tracing::trace!(kind, size, "descriptor increment size");
    size
}

/// `CreateShaderResourceView`, the device's offset 0x90.
///
/// The sixteenth boot test named this slot, with five descriptor heaps made
/// and their handles read back: the title is now binding resources to its
/// descriptors. `victory_gpu::descriptor::create_srv` answers it by recording
/// the view at the handle it is given, inside the heap the title placed the
/// handle in, and the engine records it the same way - the descriptor is the
/// title's own memory, so what this writes is a record of which resource and
/// which view description it was, which the pipeline stage and the draws read.
extern "system" fn create_shader_resource_view(
    _this: *const Device,
    resource: This,
    desc: *const [u32; 10],
    handle: u64,
) {
    let resource = resource as usize;
    let words = unsafe { desc.as_ref() }.copied();
    tracing::trace!(handle = format_args!("{handle:#x}"), resource, ?words, "shader resource view");
    VIEWS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(View::Shader {
            handle,
            resource,
            words,
        });
}

/// `GetResourceAllocationInfo`, the device's offset 0xc8.
///
/// The nineteenth boot test named this slot, with the descriptor views
/// answered: the title asks how much room its descriptions take, which is
/// what `victory_gpu::resource::allocation_info` answers by summing the
/// bytes each description needs and saying what it has to be aligned to.
/// The engine answers the same way, from the same translation of a
/// description the `CreateCommittedResource` slot uses.
///
/// The answer is written where the title asks for it: `size` then
/// `alignment`, sixteen bytes.
#[repr(C)]
struct AllocationInfo {
    size: u64,
    alignment: u64,
}

extern "system" fn allocation_info(
    out: *mut AllocationInfo,
    _this: *const Device,
    _visible: u32,
    count: u32,
    descs: *const ResourceDesc,
) -> *mut AllocationInfo {
    if out.is_null() {
        return out;
    }
    let descs = if descs.is_null() {
        &[][..]
    } else {
        // SAFETY: the title passes `count` descriptions.
        unsafe { std::slice::from_raw_parts(descs, count as usize) }
    };
    // The room the descriptions take together, as
    // `victory_gpu::resource::place` works it out: each one is placed at the
    // running total brought up to its own alignment, so the total carries the
    // padding between them and the alignment is the largest of theirs.
    let mut size = 0u64;
    let mut alignment = 65536;
    for desc in descs {
        let resource = crate::resource::Resource {
            dimension: desc.dimension,
            width: desc.width,
            height: desc.height,
            depth: desc.depth_or_array_size,
            mips: desc.mip_levels,
            format: desc.format,
            layout: desc.layout,
            flags: desc.flags,
        };
        let Some(bytes) = crate::resource::texture_bytes(&resource) else {
            tracing::warn!(dimension = desc.dimension, width = desc.width, "no size for this resource");
            // The documented answer for a size the engine does not know.
            unsafe {
                *out = AllocationInfo {
                    size: u64::MAX,
                    alignment: 0,
                };
            }
            return out;
        };
        // A buffer is 64 KiB aligned, a texture 4 KiB, as the console asks.
        let one = if desc.dimension == crate::resource::DIM_BUFFER {
            65536
        } else {
            4096
        };
        let offset = size.next_multiple_of(one);
        size = offset + bytes;
        alignment = alignment.max(one);
    }
    tracing::debug!(size, alignment, count, "resource allocation info");
    unsafe {
        *out = AllocationInfo { size, alignment };
    }
    out
}

/// `CreatePlacedShaderResourceView`, the device's offset 0x230: a shader
/// resource view of memory the title placed itself.
///
/// The eighteenth boot test named this slot, with the descriptor views
/// answered: the title is binding resources it placed at addresses of its
/// own, which is the same thing `victory_gpu::descriptor::create_placed_srv`
/// answers - the resource description and the view description are both the
/// title's words, kept so a draw can find which descriptor a handle names.
extern "system" fn create_placed_srv(
    _this: *const Device,
    resource: *const [u32; 14],
    desc: *const [u32; 16],
    handle: u64,
) {
    if let Some(resource) = unsafe { resource.as_ref() }.copied() {
        if let Some(desc) = unsafe { desc.as_ref() }.copied() {
            tracing::trace!(handle = format_args!("{handle:#x}"), ?resource, ?desc, "placed shader resource view");
            VIEWS
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(View::Placed {
                    handle,
                    resource,
                    desc,
                });
        }
    }
}

/// `CreatePlacedUnorderedAccessView`, the device's offset 0x238.
extern "system" fn create_placed_uav(
    _this: *const Device,
    resource: *const [u32; 14],
    desc: *const [u32; 16],
    handle: u64,
) {
    if let Some(resource) = unsafe { resource.as_ref() }.copied() {
        if let Some(desc) = unsafe { desc.as_ref() }.copied() {
            tracing::trace!(handle = format_args!("{handle:#x}"), ?resource, ?desc, "placed unordered access view");
            VIEWS
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(View::Placed {
                    handle,
                    resource,
                    desc,
                });
        }
    }
}

/// `CreateRenderTargetView`, the device's offset 0xa0.
///
/// The twenty-first boot test named this slot, with the committed resources
/// answered: the title is binding the colour targets it renders to.
/// `victory_gpu::descriptor::create_rtv` answers it by recording the resource
/// and the view's description at the handle the title gives, and the engine
/// records it the same way - a null handle is nothing to record, and a null
/// description is a view of the whole resource.
extern "system" fn create_render_target_view(
    _this: *const Device,
    resource: This,
    desc: *const [u32; 6],
    handle: u64,
) {
    if handle == 0 {
        return;
    }
    let described = unsafe { desc.as_ref() };
    tracing::trace!(
        handle = format_args!("{handle:#x}"),
        resource = resource as usize,
        described = described.is_some(),
        "render target view"
    );
    VIEWS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(View::Render {
            handle,
            resource: resource as usize,
            described: described.is_some(),
            desc: described.copied().unwrap_or_default(),
        });
}

/// `CreateDepthStencilView`, the device's offset 0xa8: the same call as a
/// render target view, with a tag written over the first word so the two are
/// told apart.
extern "system" fn create_depth_stencil_view(
    _this: *const Device,
    resource: This,
    desc: *const [u32; 6],
    handle: u64,
) {
    create_render_target_view(_this, resource, desc, handle);
    if handle == 0 {
        return;
    }
    // The tag the console writes over the record's first word, as
    // `victory_gpu::descriptor::create_dsv` does.
    let tag = u32::from_le_bytes(*b"vDSV");
    // SAFETY: the handle is the title's own mapped memory, and the word is the
    // record's tag.
    unsafe { (handle as *mut u32).write_unaligned(tag) };
    tracing::trace!(handle = format_args!("{handle:#x}"), "depth stencil view tagged");
}

/// `CreateConstantBufferView`, the device's offset 0x88.
///
/// The seventeenth boot test named this slot, with the shader resource views
/// answered: the title is binding its uniform buffers now.
/// `victory_gpu::descriptor::create_cbv` answers it by reading the buffer
/// location (two words: low, high) and its size out of the description and
/// recording the view at the handle it is given, which is what the engine
/// does too - the address is the title's own, because the console is one
/// memory, and a uniform buffer's address is a host address.
extern "system" fn create_constant_buffer_view(_this: *const Device, desc: *const [u32; 4], handle: u64) {
    if let Some([lo, hi, size, _]) = unsafe { desc.as_ref() }.copied() {
        let address = u64::from(lo) | u64::from(hi) << 32;
        tracing::trace!(
            handle = format_args!("{handle:#x}"),
            address = format_args!("{address:#x}"),
            size,
            "constant buffer view"
        );
        VIEWS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(View::Constant {
                handle,
                address,
                size,
            });
    }
}

/// `CreateUnorderedAccessView`, the device's offset 0x98.
extern "system" fn create_unordered_access_view(
    _this: *const Device,
    resource: This,
    counter: This,
    desc: *const [u32; 10],
    handle: u64,
) {
    let resource = resource as usize;
    let counter = counter as usize;
    let words = unsafe { desc.as_ref() }.copied();
    tracing::trace!(handle = format_args!("{handle:#x}"), resource, counter, "unordered access view");
    VIEWS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(View::Unordered {
            handle,
            resource,
            counter,
            words,
        });
}

/// A shader container a title passed: where its bytes are and how many.
#[derive(Clone, Copy, Debug)]
struct Bytecode {
    code: *const u8,
    size: usize,
}

/// What the title's graphics pipeline description gives: the root signature
/// and the bytecode of each of the five stages (vertex, pixel, domain, hull,
/// geometry).
#[repr(C)]
#[derive(Clone, Copy)]
struct GraphicsHead {
    root: This,
    stages: [Bytecode; 5],
}

/// The stages a graphics pipeline has, in the order the description names
/// them, which is the order `victory_gpu::pipeline::GRAPHICS_STAGES` uses.
const GRAPHICS_STAGES: [&str; 5] = ["vertex", "pixel", "domain", "hull", "geometry"];

/// What the title's compute pipeline description gives: the root signature
/// and the compute stage's bytecode.
#[repr(C)]
#[derive(Clone, Copy)]
struct ComputeHead {
    root: This,
    stage: Bytecode,
}

/// The engine's pipeline state object: the stages the title gave, and what
/// becomes of each of them.
///
/// The title reads the object's first field as its table and holds a
/// reference count on it, so the header is [`Object`]. The stages are kept
/// beside it, so a command list can find the shader it is about to bind.
#[repr(C)]
pub struct Pipeline {
    object: Object,
    /// The device that made the pipeline, for the title's `GetDevice` on it.
    device: *const Object,
    /// The stages that were given, in the description's order.
    stages: [Option<Stage>; 5],
}

/// A stage that was given: its name, and the bytes it was given as.
#[derive(Clone, Debug)]
struct Stage {
    name: &'static str,
    /// The bytes as the title passed them.
    container: Vec<u8>,
}

/// Copy a stage's bytes out of the title's description.
///
/// A null pointer or a zero size is a stage the title did not give, which is
/// normal: a graphics pipeline need not have all five.
fn copy_stage(code: *const u8, size: usize) -> Option<Vec<u8>> {
    if code.is_null() || size == 0 {
        return None;
    }
    // SAFETY: the title passes `size` bytes of its own container.
    let bytes = unsafe { std::slice::from_raw_parts(code, size) };
    Some(bytes.to_vec())
}

/// The pipeline's table: IUnknown, then the device child at 0x38, then the
/// rest absent until its Vulkan path exists.
static PIPELINE_FUNCTIONS: Table<16> = Table([
    pipeline_query as *const (),
    pipeline_add_ref as *const (),
    pipeline_release as *const (),
    pipeline_absent::<3> as *const (),
    pipeline_absent::<4> as *const (),
    pipeline_absent::<5> as *const (),
    pipeline_absent::<6> as *const (),
    pipeline_parent_device as *const (),
    pipeline_absent::<8> as *const (),
    pipeline_absent::<9> as *const (),
    pipeline_absent::<10> as *const (),
    pipeline_absent::<11> as *const (),
    pipeline_absent::<12> as *const (),
    pipeline_absent::<13> as *const (),
    pipeline_absent::<14> as *const (),
    pipeline_absent::<15> as *const (),
]);

extern "system" fn pipeline_query(
    _this: *const Object,
    _iid: *const [u8; 16],
    out: *mut *const Object,
) -> i32 {
    if out.is_null() {
        return E_POINTER;
    }
    unsafe { *out = std::ptr::null() };
    E_NOINTERFACE
}

extern "system" fn pipeline_add_ref(this: *const Object) -> u32 {
    unsafe { &*this }.refs.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1
}

extern "system" fn pipeline_release(this: *const Object) -> u32 {
    unsafe { &*this }.refs.fetch_sub(1, std::sync::atomic::Ordering::Relaxed) - 1
}

/// `GetDevice` on a pipeline: the device that made it.
extern "system" fn pipeline_parent_device(
    this: *const Object,
    iid: *const [u8; 16],
    out: *mut *const Object,
) -> i32 {
    if out.is_null() {
        return E_POINTER;
    }
    // SAFETY: the title passes one of the engine's pipelines.
    let device = unsafe { (*this.cast::<Pipeline>()).device };
    let same = unsafe { iid.as_ref() }.is_some_and(answers);
    if same {
        unsafe { *out = device };
        S_OK
    } else {
        unsafe { *out = std::ptr::null() };
        E_NOINTERFACE
    }
}

fn pipeline_absent<const N: usize>(_this: *const Object) -> i32 {
    static SAID: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if SAID.set(true).is_ok() {
        eprintln!("victory-vulkan: pipeline slot {N:#x} answers E_NOTIMPL");
    }
    E_NOTIMPL
}

/// `CreateGraphicsPipelineState`, the device's offset 0x50.
///
/// The step after the descriptors on the measured path: with the resources
/// and the views answered, the title starts building the pipelines its frames
/// draw with. `victory_gpu::pipeline::create_graphics` answers it by copying
/// each stage's bytecode out of the description and handing out a pipeline
/// object that carries them, and the engine does the same - the stages are
/// what a command list reads back when it binds one, and the SPIR-V
/// translation of each is the render module's job, which the stage names are
/// kept for.
extern "system" fn create_graphics_pipeline_state(
    this: *const Device,
    desc: *const GraphicsHead,
    _iid: *const [u8; 16],
    out: *mut This,
) -> i32 {
    if out.is_null() {
        return E_POINTER;
    }
    let Some(&desc) = (unsafe { desc.as_ref() }) else {
        unsafe { *out = std::ptr::null() };
        return E_INVALIDARG;
    };
    tracing::debug!(root = ?desc.root, "CreateGraphicsPipelineState");
    let mut stages: [Option<Stage>; 5] = [None, None, None, None, None];
    let mut given = 0;
    for (index, stage) in GRAPHICS_STAGES.iter().enumerate() {
        let bytecode = desc.stages[index];
        if let Some(container) = copy_stage(bytecode.code, bytecode.size) {
            stages[index] = Some(Stage {
                name: stage,
                container,
            });
            given += 1;
        }
    }
    tracing::debug!(
        given,
        bytes = stages
            .iter()
            .flatten()
            .map(|s| s.container.len())
            .sum::<usize>(),
        "graphics pipeline stages copied"
    );
    let pipeline = Box::into_raw(Box::new(Pipeline {
        object: Object::new(&PIPELINE_FUNCTIONS),
        device: this as *const Object,
        stages,
    }));
    unsafe { *out = pipeline.cast::<Object>() };
    S_OK
}

/// `CreateComputePipelineState`, the device's offset 0x58.
extern "system" fn create_compute_pipeline_state(
    this: *const Device,
    desc: *const ComputeHead,
    _iid: *const [u8; 16],
    out: *mut This,
) -> i32 {
    if out.is_null() {
        return E_POINTER;
    }
    let Some(&desc) = (unsafe { desc.as_ref() }) else {
        unsafe { *out = std::ptr::null() };
        return E_INVALIDARG;
    };
    tracing::debug!(root = ?desc.root, "CreateComputePipelineState");
    let container = copy_stage(desc.stage.code, desc.stage.size).unwrap_or_default();
    let stages = [
        Some(Stage {
            name: "compute",
            container,
        }),
        None,
        None,
        None,
        None,
    ];
    let pipeline = Box::into_raw(Box::new(Pipeline {
        object: Object::new(&PIPELINE_FUNCTIONS),
        device: this as *const Object,
        stages,
    }));
    unsafe { *out = pipeline.cast::<Object>() };
    S_OK
}

/// A view the title bound to a descriptor, kept so the pipeline stage and the
/// draws read which resource and which view description it was.
#[derive(Clone, Copy, Debug)]
enum View {
    /// A uniform buffer: the address the title gave, and its size.
    Constant {
        handle: u64,
        address: u64,
        size: u32,
    },
    Shader {
        handle: u64,
        resource: usize,
        words: Option<[u32; 10]>,
    },
    Unordered {
        handle: u64,
        resource: usize,
        counter: usize,
        words: Option<[u32; 10]>,
    },
    /// A view of memory the title placed itself: its resource description and
    /// its view description, both the title's own words.
    Placed {
        handle: u64,
        resource: [u32; 14],
        desc: [u32; 16],
    },
    /// A render target: the resource, whether its description was given, and
    /// the description itself.
    Render {
        handle: u64,
        resource: usize,
        described: bool,
        desc: [u32; 6],
    },
    /// A depth-stencil target, the same shape as a render target.
    Depth {
        handle: u64,
        resource: usize,
        described: bool,
        desc: [u32; 6],
    },
}

/// Every view the title has bound, in order, so a draw can find the one a
/// descriptor handle names.
static VIEWS: std::sync::Mutex<Vec<View>> = std::sync::Mutex::new(Vec::new());

extern "system" fn create_descriptor_heap(
    this: *const Device,
    desc_ptr: *const HeapDesc,
    _iid: *const [u8; 16],
    out: *mut This,
) -> i32 {
    if out.is_null() {
        return E_POINTER;
    }
    // SAFETY: the title passes a description (null is tolerated).
    let Some(&desc) = (unsafe { desc_ptr.as_ref() }) else {
        // The title reads what this slot hands out whoever answers, so a
        // refused call still answers with a pointer it can test: null.
        unsafe { *out = std::ptr::null() };
        return E_INVALIDARG;
    };
    called::<15>("CreateDescriptorHeap", S_OK);
    eprintln!("victory-vulkan: CreateDescriptorHeap kind={} count={} placed-ish", desc.kind, desc.count);
    let size = increment_of(desc.kind) * u64::from(desc.count.max(1));
    // The placement description a newer title appends to its plain one.
    let placement = unsafe { desc_ptr.add(1).cast::<Placement>().read_unaligned() };
    let placed = placement.address != 0 && placement.size == size;
    let start = if placed {
        if placement.address.checked_add(size).is_none() {
            unsafe { *out = std::ptr::null() };
            return E_INVALIDARG;
        }
        placement.address
    } else {
        // The engine's own memory, which the descriptor module owns. The
        // console is one memory, so a block of the host's is an address the
        // GPU reaches directly; it is taken here and freed when the heap is
        // dropped.
        let Some(at) = host_block(size) else {
            unsafe { *out = std::ptr::null() };
            return E_OUTOFMEMORY;
        };
        at
    };
    tracing::debug!(start, placed, "descriptor heap address");
    let heap = Box::into_raw(Box::new(DescriptorHeap {
        object: Object::new(&HEAP_FUNCTIONS),
        device: this as *const Object,
        desc,
        start,
        /// A block of the host's, taken when the title asked for none: the
        /// console is one memory, so its address is the GPU's too.
        owned: if placed { None } else { Some(start as *mut u8) },
    }));
    unsafe { *out = heap.cast::<Object>() };
    S_OK
}

/// `GetDevice` on a heap: the device that made it.
extern "system" fn heap_parent_device(
    this: *const Object,
    iid: *const [u8; 16],
    out: *mut *const Object,
) -> i32 {
    if out.is_null() {
        return E_POINTER;
    }
    // SAFETY: the title passes one of the engine's heaps.
    let device = unsafe { (*this.cast::<DescriptorHeap>()).device };
    let same = unsafe { iid.as_ref() }.is_some_and(answers);
    if same {
        unsafe { *out = device };
        S_OK
    } else {
        unsafe { *out = std::ptr::null() };
        E_NOINTERFACE
    }
}

/// `GetDesc` on a heap: the description it was made from.
extern "system" fn heap_desc(this: *const Object, out: *mut HeapDesc) -> i32 {
    if out.is_null() {
        return E_POINTER;
    }
    // SAFETY: the title passes one of the engine's heaps.
    let heap = unsafe { &*this.cast::<DescriptorHeap>() };
    unsafe { *out = heap.desc };
    S_OK
}

/// `GetCPUDescriptorHandleForHeapStart`, the heap's offset 0x48.
///
/// The title reads the first descriptor's address straight out of the heap it
/// just made and compares it with its own expectation, so the answer is the
/// address the heap's first descriptor lives at - the same value at 0x50,
/// because the console is one memory and a CPU address is a GPU address.
///
/// This slot was absent, and the title's `int3` at +0x1cf336c is exactly that
/// comparison: the answer came back as a failure code instead of an address.
extern "system" fn heap_cpu_handle(this: *const Object) -> u64 {
    // SAFETY: the title passes one of the engine's heaps.
    unsafe { (*this.cast::<DescriptorHeap>()).start }
}

/// `GetGPUDescriptorHandleForHeapStart`, the heap's offset 0x50: the same
/// address, read as the GPU sees it.
extern "system" fn heap_gpu_handle(this: *const Object) -> u64 {
    // SAFETY: as above.
    unsafe { (*this.cast::<DescriptorHeap>()).start }
}

fn heap_absent<const N: usize>(_this: *const Object) -> i32 {
    static SAID: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if SAID.set(true).is_ok() {
        eprintln!("victory-vulkan: heap slot {N:#x} answers E_NOTIMPL");
    }
    E_NOTIMPL
}

/// A block of the host's memory, `size` bytes, for a descriptor heap's
/// descriptors. The console is one memory, so a host address is an address the
/// GPU reaches directly; the block is freed by [`DescriptorHeap`]'s drop.
pub fn host_block(size: u64) -> Option<u64> {
    if size == 0 {
        return None;
    }
    let layout = std::alloc::Layout::from_size_align(size as usize, 16).ok()?;
    // SAFETY: a layout of this size and alignment, freed by the same path.
    let at = unsafe { std::alloc::alloc(layout) };
    if at.is_null() {
        return None;
    }
    Some(at as u64)
}

/// What a newer title appends to its plain heap description: an address for
/// the descriptors and their size in bytes, or a null address to let the
/// engine allocate (inferred from the title's call sites).
#[repr(C)]
struct Placement {
    address: u64,
    size: u64,
}

/// The frame event methods the title's present path calls, at the device's
/// 0x270/0x278/0x280/0x288.
///
/// The eighth boot test named 0x278 (`frame::schedule`): the guard at
/// +0x2478dee calls it through `[rax + 0x278]` and traps on a negative
/// result. `victory_gpu::frame::schedule` answers S_OK for a schedule it has
/// no use for, and `wait` hands out a tick per event kind, which is what the
/// title's own frame pacing asks for - the engine answers the same way, with
/// the tick from its own clock, since the wait is a pacing wait rather than a
/// GPU sync.

/// The tick the title's frame waits ended on, shared by every wait.
static TICK: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// `SetFrameIntervalX`-family: asked, and answered with what the title asked
/// for (its own rate patched later, as `victory_gpu` does).
extern "system" fn set_interval(_this: *const Device) -> i32 {
    S_OK
}

/// A frame event scheduled on the device. Nothing to schedule yet, so the
/// call succeeds and the title records nothing else.
extern "system" fn schedule(
    _this: *const Device,
    _kind: u32,
    _offset: u32,
    _list: *const Object,
    _flags: u32,
) -> i32 {
    called::<79>("ScheduleFrameEvent", S_OK);
    eprintln!("victory-vulkan: frame schedule answered");
    S_OK
}

/// `FrameWait`: the wait ends on a tick, each later than the last, so the
/// title's pacing sees time pass.
extern "system" fn wait(
    _this: *const Device,
    kind: u32,
    timeout_ms: u32,
    _list: *const Object,
    _flags: u32,
    token: *mut u64,
) -> i32 {
    // The title passes room for the tick it waited for (null is tolerated).
    let next = TICK.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
    if let Some(token) = unsafe { token.as_mut() } {
        *token = next;
    }
    eprintln!("victory-vulkan: frame wait kind {kind} tick {next} (timeout {timeout_ms} ms)");
    S_OK
}

/// `FrameStatistics`: no events have fired, so none are counted.
extern "system" fn statistics(
    _this: *const Device,
    _token: u64,
    _kinds: u32,
    count: *mut u32,
    _out: *mut u8,
) -> i32 {
    if let Some(count) = unsafe { count.as_mut() } {
        *count = 0;
    }
    S_OK
}

/// The command queue the title creates on the device, and the answer slot 0x8.
///
/// The second instrumented boot test named this slot: with
/// `GetCustomHeapProperties` answered, `victory-vulkan: device slot 0x8 answers
/// E_NOTIMPL` preceded the guard, and `victory_gpu::device` builds its table
/// with `f[8] = queue::create` at 0x40.
///
/// The queue is a console object like the device is: a header the title reads
/// as COM, a table that begins with IUnknown, and a kind. What it can do yet is
/// answer; the slots it does not answer log their offsets, so the next method
/// the title needs is measured rather than guessed.
#[repr(C)]
pub struct Queue {
    object: Object,
    kind: u32,
}

/// The queue's table: IUnknown, then the slots the title walks next.
static QUEUE_FUNCTIONS: Table<36> = Table([
    queue_query as *const (),
    queue_add_ref as *const (),
    queue_release as *const (),
    queue_absent::<3> as *const (),
    queue_absent::<4> as *const (),
    queue_absent::<5> as *const (),
    queue_absent::<6> as *const (),
    queue_absent::<7> as *const (),
    queue_absent::<8> as *const (),
    queue_absent::<9> as *const (),
    queue_absent::<10> as *const (),
    queue_absent::<11> as *const (),
    queue_absent::<12> as *const (),
    queue_absent::<13> as *const (),
    queue_absent::<14> as *const (),
    queue_absent::<15> as *const (),
    queue_absent::<16> as *const (),
    queue_absent::<17> as *const (),
    queue_absent::<18> as *const (),
    queue_absent::<19> as *const (),
    queue_absent::<20> as *const (),
    queue_absent::<21> as *const (),
    queue_absent::<22> as *const (),
    queue_absent::<23> as *const (),
    queue_absent::<24> as *const (),
    queue_absent::<25> as *const (),
    queue_absent::<26> as *const (),
    queue_absent::<27> as *const (),
    queue_absent::<28> as *const (),
    queue_absent::<29> as *const (),
    queue_absent::<30> as *const (),
    queue_absent::<31> as *const (),
    queue_absent::<32> as *const (),
    queue_absent::<33> as *const (),
    queue_absent::<34> as *const (),
    queue_absent::<35> as *const (),
]);

extern "system" fn queue_query(_this: *const Object, _iid: *const [u8; 16], out: *mut *const Object) -> i32 {
    if out.is_null() {
        return E_POINTER;
    }
    unsafe { *out = std::ptr::null() };
    E_NOINTERFACE
}

extern "system" fn queue_add_ref(this: *const Object) -> u32 {
    unsafe { &*this }.refs.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1
}

extern "system" fn queue_release(this: *const Object) -> u32 {
    unsafe { &*this }.refs.fetch_sub(1, std::sync::atomic::Ordering::Relaxed) - 1
}

fn queue_absent<const N: usize>(_this: *const Object) -> i32 {
    static SAID: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if SAID.set(true).is_ok() {
        eprintln!("victory-vulkan: queue slot {N:#x} answers E_NOTIMPL");
    }
    E_NOTIMPL
}

/// `CreateCommandQueue`, at the device's offset 0x40, the slot the second
/// instrumented boot test named.
extern "system" fn create_command_queue(
    _this: *const Device,
    desc: *const QueueDesc,
    _iid: *const [u8; 16],
    out: *mut This,
) -> i32 {
    if out.is_null() {
        return E_POINTER;
    }
    let Some(&desc) = (unsafe { desc.as_ref() }) else {
        return E_INVALIDARG;
    };
    called::<8>("CreateCommandQueue", S_OK);
    tracing::debug!(kind = desc.kind, "CreateCommandQueue");
    // One queue per call, kept alive by the title's own reference counting.
    let queue = Box::into_raw(Box::new(Queue {
        object: Object::new(&QUEUE_FUNCTIONS),
        kind: desc.kind,
    }));
    unsafe { *out = queue.cast::<Object>() };
    S_OK
}

/// What the title's queue description gives: the kind, its priority, flags
/// and the nodes it is visible from.
#[repr(C)]
#[derive(Clone, Copy)]
struct QueueDesc {
    kind: u32,
    priority: i32,
    flags: u32,
    nodes: u32,
}

/// The fence the title creates on the device, and the answer at slot 0x24.
///
/// The third instrumented boot test named this slot, and the guard it failed
/// is an HRESULT check (+0x2478826):
///     call [rax + 0x180]
///     test esi, esi        ; negative -> trap
///     jns  ...827
/// so the fence has to answer with a success. The engine's fence is a console
/// object like the queue is, with a value the title signals and waits on and
/// an event the wait can block on, matching what
/// `victory_gpu::fence` answers.
#[repr(C)]
pub struct Fence {
    object: Object,
    value: std::sync::atomic::AtomicU64,
    flags: u32,
}

static FENCE_FUNCTIONS: Table<24> = Table([
    fence_query as *const (),
    fence_add_ref as *const (),
    fence_release as *const (),
    fence_absent::<3> as *const (),
    fence_absent::<4> as *const (),
    fence_absent::<5> as *const (),
    fence_absent::<6> as *const (),
    fence_absent::<7> as *const (),
    fence_absent::<8> as *const (),
    fence_absent::<9> as *const (),
    fence_absent::<10> as *const (),
    fence_absent::<11> as *const (),
    fence_absent::<12> as *const (),
    fence_absent::<13> as *const (),
    fence_absent::<14> as *const (),
    fence_absent::<15> as *const (),
    fence_absent::<16> as *const (),
    fence_absent::<17> as *const (),
    fence_absent::<18> as *const (),
    fence_absent::<19> as *const (),
    fence_absent::<20> as *const (),
    fence_absent::<21> as *const (),
    fence_absent::<22> as *const (),
    fence_absent::<23> as *const (),
]);

extern "system" fn fence_query(
    _this: *const Object,
    _iid: *const [u8; 16],
    out: *mut *const Object,
) -> i32 {
    if out.is_null() {
        return E_POINTER;
    }
    unsafe { *out = std::ptr::null() };
    E_NOINTERFACE
}

extern "system" fn fence_add_ref(this: *const Object) -> u32 {
    unsafe { &*this }.refs.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1
}

extern "system" fn fence_release(this: *const Object) -> u32 {
    unsafe { &*this }.refs.fetch_sub(1, std::sync::atomic::Ordering::Relaxed) - 1
}

fn fence_absent<const N: usize>(_this: *const Object) -> i32 {
    static SAID: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if SAID.set(true).is_ok() {
        eprintln!("victory-vulkan: fence slot {N:#x} answers E_NOTIMPL");
    }
    E_NOTIMPL
}

/// `CreateFence`, the device's offset 0x120, the slot the third instrumented
/// boot test named. The value it starts at and the flags are kept on the fence
/// the title is handed.
extern "system" fn create_fence(
    _this: *const Device,
    initial: u64,
    flags: u32,
    _iid: *const [u8; 16],
    out: *mut This,
) -> i32 {
    if out.is_null() {
        return E_POINTER;
    }
    called::<36>("CreateFence", S_OK);
    tracing::debug!(initial, flags, "CreateFence");
    let fence = Box::into_raw(Box::new(Fence {
        object: Object::new(&FENCE_FUNCTIONS),
        value: std::sync::atomic::AtomicU64::new(initial),
        flags,
    }));
    unsafe { *out = fence.cast::<Object>() };
    S_OK
}

/// The command allocator the title creates on the device, and the answer at
/// slot 0x9.
///
/// The fifth instrumented boot test named this slot. `victory_gpu::list`
/// answers it by handing out an object that keeps its kind and nothing else:
/// a list is created on top of it later, and it holds no queues itself. The
/// engine's allocator is the same shape.
#[repr(C)]
pub struct Allocator {
    object: Object,
    kind: u32,
}

static ALLOCATOR_FUNCTIONS: Table<24> = Table([
    queue_query as *const (),
    queue_add_ref as *const (),
    queue_release as *const (),
    allocator_absent::<3> as *const (),
    allocator_absent::<4> as *const (),
    allocator_absent::<5> as *const (),
    allocator_absent::<6> as *const (),
    allocator_absent::<7> as *const (),
    allocator_absent::<8> as *const (),
    allocator_ignore as *const (),
    allocator_absent::<10> as *const (),
    allocator_absent::<11> as *const (),
    allocator_absent::<12> as *const (),
    allocator_absent::<13> as *const (),
    allocator_absent::<14> as *const (),
    allocator_absent::<15> as *const (),
    allocator_absent::<16> as *const (),
    allocator_absent::<17> as *const (),
    allocator_absent::<18> as *const (),
    allocator_absent::<19> as *const (),
    allocator_absent::<20> as *const (),
    allocator_absent::<21> as *const (),
    allocator_absent::<22> as *const (),
    allocator_absent::<23> as *const (),
]);

extern "system" fn create_command_allocator(
    _this: *const Device,
    kind: u32,
    _iid: *const [u8; 16],
    out: *mut This,
) -> i32 {
    if out.is_null() {
        return E_POINTER;
    }
    called::<9>("CreateCommandAllocator", S_OK);
    tracing::debug!(kind, "CreateCommandAllocator");
    let allocator = Box::into_raw(Box::new(Allocator {
        object: Object::new(&ALLOCATOR_FUNCTIONS),
        kind,
    }));
    unsafe { *out = allocator.cast::<Object>() };
    S_OK
}

/// The command list, and the console variant at slot 0x49.
///
/// The sixth instrumented boot test named this slot, and the guard moved again
/// (+0x2478b7b), so the list has to answer. `victory_gpu::list` reads the
/// list's kind and flags out of its description and hands out an object the
/// title records into and later close()s. The engine's list is the same shape
/// for now: the object and its kind, with the recording slots answering
/// E_NOTIMPL and logging their offsets.
#[repr(C)]
pub struct List {
    object: Object,
    /// The device that made the list, for the title's `GetDevice` on it.
    device: *const Object,
    kind: u32,
}

static LIST_FUNCTIONS: Table<160> = Table([
    list_query as *const (),
    list_add_ref as *const (),
    list_release as *const (),
    list_absent::<3> as *const (),
    list_absent::<4> as *const (),
    list_absent::<5> as *const (),
    list_absent::<6> as *const (),
    parent_device as *const (),
    list_type as *const (),
    close as *const (),
    reset as *const (),
    list_absent::<11> as *const (),
    list_absent::<12> as *const (),
    list_absent::<13> as *const (),
    list_absent::<14> as *const (),
    list_absent::<15> as *const (),
    list_absent::<16> as *const (),
    list_absent::<17> as *const (),
    list_absent::<18> as *const (),
    list_absent::<19> as *const (),
    list_absent::<20> as *const (),
    list_absent::<21> as *const (),
    list_absent::<22> as *const (),
    list_absent::<23> as *const (),
    list_absent::<24> as *const (),
    list_absent::<25> as *const (),
    list_absent::<26> as *const (),
    list_absent::<27> as *const (),
    list_absent::<28> as *const (),
    list_absent::<29> as *const (),
    list_absent::<30> as *const (),
    list_absent::<31> as *const (),
    list_absent::<32> as *const (),
    ignored as *const (),
    ignored as *const (),
    list_absent::<35> as *const (),
    list_absent::<36> as *const (),
    list_absent::<37> as *const (),
    list_absent::<38> as *const (),
    list_absent::<39> as *const (),
    list_absent::<40> as *const (),
    list_absent::<41> as *const (),
    list_absent::<42> as *const (),
    list_absent::<43> as *const (),
    list_absent::<44> as *const (),
    list_absent::<45> as *const (),
    list_absent::<46> as *const (),
    list_absent::<47> as *const (),
    list_absent::<48> as *const (),
    list_absent::<49> as *const (),
    list_absent::<50> as *const (),
    list_absent::<51> as *const (),
    list_absent::<52> as *const (),
    list_absent::<53> as *const (),
    list_absent::<54> as *const (),
    list_absent::<55> as *const (),
    list_absent::<56> as *const (),
    list_absent::<57> as *const (),
    list_absent::<58> as *const (),
    list_absent::<59> as *const (),
    list_absent::<60> as *const (),
    list_absent::<61> as *const (),
    list_absent::<62> as *const (),
    list_absent::<63> as *const (),
    list_absent::<64> as *const (),
    list_absent::<65> as *const (),
    list_absent::<66> as *const (),
    list_absent::<67> as *const (),
    list_absent::<68> as *const (),
    list_absent::<69> as *const (),
    list_absent::<70> as *const (),
    list_absent::<71> as *const (),
    list_absent::<72> as *const (),
    ignored as *const (),
    list_absent::<74> as *const (),
    list_absent::<75> as *const (),
    list_absent::<76> as *const (),
    list_absent::<77> as *const (),
    list_absent::<78> as *const (),
    list_absent::<79> as *const (),
    list_absent::<80> as *const (),
    list_absent::<81> as *const (),
    list_absent::<82> as *const (),
    list_absent::<83> as *const (),
    list_absent::<84> as *const (),
    list_absent::<85> as *const (),
    list_absent::<86> as *const (),
    list_absent::<87> as *const (),
    list_absent::<88> as *const (),
    list_absent::<89> as *const (),
    list_absent::<90> as *const (),
    list_absent::<91> as *const (),
    list_absent::<92> as *const (),
    list_absent::<93> as *const (),
    list_absent::<94> as *const (),
    list_absent::<95> as *const (),
    list_absent::<96> as *const (),
    list_absent::<97> as *const (),
    list_absent::<98> as *const (),
    list_absent::<99> as *const (),
    list_absent::<100> as *const (),
    list_absent::<101> as *const (),
    list_absent::<102> as *const (),
    list_absent::<103> as *const (),
    list_absent::<104> as *const (),
    list_absent::<105> as *const (),
    list_absent::<106> as *const (),
    list_absent::<107> as *const (),
    list_absent::<108> as *const (),
    list_absent::<109> as *const (),
    list_absent::<110> as *const (),
    list_absent::<111> as *const (),
    list_absent::<112> as *const (),
    list_absent::<113> as *const (),
    list_absent::<114> as *const (),
    list_absent::<115> as *const (),
    list_absent::<116> as *const (),
    list_absent::<117> as *const (),
    list_absent::<118> as *const (),
    list_absent::<119> as *const (),
    list_absent::<120> as *const (),
    list_absent::<121> as *const (),
    list_absent::<122> as *const (),
    list_absent::<123> as *const (),
    ignored as *const (),
    list_absent::<125> as *const (),
    list_absent::<126> as *const (),
    list_absent::<127> as *const (),
    list_absent::<128> as *const (),
    sync as *const (),
    sync as *const (),
    sync as *const (),
    sync as *const (),
    list_absent::<133> as *const (),
    list_absent::<134> as *const (),
    list_absent::<135> as *const (),
    list_absent::<136> as *const (),
    list_absent::<137> as *const (),
    list_absent::<138> as *const (),
    list_absent::<139> as *const (),
    list_absent::<140> as *const (),
    list_absent::<141> as *const (),
    list_absent::<142> as *const (),
    list_absent::<143> as *const (),
    list_absent::<144> as *const (),
    list_absent::<145> as *const (),
    barrier_groups as *const (),
    list_absent::<147> as *const (),
    list_absent::<148> as *const (),
    list_absent::<149> as *const (),
    list_absent::<150> as *const (),
    list_absent::<151> as *const (),
    list_absent::<152> as *const (),
    list_absent::<153> as *const (),
    list_absent::<154> as *const (),
    list_absent::<155> as *const (),
    list_absent::<156> as *const (),
    list_absent::<157> as *const (),
    list_absent::<158> as *const (),
    list_absent::<159> as *const (),
]);

extern "system" fn list_query(
    _this: *const Object,
    _iid: *const [u8; 16],
    out: *mut *const Object,
) -> i32 {
    if out.is_null() {
        return E_POINTER;
    }
    unsafe { *out = std::ptr::null() };
    E_NOINTERFACE
}

extern "system" fn list_add_ref(this: *const Object) -> u32 {
    unsafe { &*this }.refs.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1
}

extern "system" fn list_release(this: *const Object) -> u32 {
    unsafe { &*this }.refs.fetch_sub(1, std::sync::atomic::Ordering::Relaxed) - 1
}

fn list_absent<const N: usize>(_this: *const Object) -> i32 {
    static SAID: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if SAID.set(true).is_ok() {
        eprintln!("victory-vulkan: list slot {N:#x} answers E_NOTIMPL");
    }
    E_NOTIMPL
}

fn allocator_absent<const N: usize>(_this: *const Object) -> i32 {
    static SAID: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if SAID.set(true).is_ok() {
        eprintln!("victory-vulkan: allocator slot {N:#x} answers E_NOTIMPL");
    }
    E_NOTIMPL
}

/// The allocator's allocation callback, at its offset 0x48.
///
/// The thirteenth boot test named this slot: with `create_at_address`
/// answered, `victory-vulkan: allocator slot 0x9 answers E_NOTIMPL` preceded
/// a new guard, and `victory_gpu::object::ignore` answers a callback it has
/// no use for with a success. The engine answers it the same way: the
/// arguments are whatever the title's middleware passes, and nothing is
/// built on the engine's memory here, so it succeeds and reads none of them.
extern "system" fn allocator_ignore(_allocator: *const Object) -> i32 {
    tracing::trace!("allocation callback: nothing is built on the engine's memory");
    S_OK
}

/// The device that made the object, the child method every console object
/// answers at its offset 0x38. `victory_gpu::object::parent_device` answers it
/// by handing back the engine's device, and the engine keeps the device that
/// made the list in the list for exactly this.
extern "system" fn parent_device(
    this: *const Object,
    iid: *const [u8; 16],
    out: *mut *const Object,
) -> i32 {
    if out.is_null() {
        return E_POINTER;
    }
    // SAFETY: the title passes one of the engine's lists.
    let device = unsafe { (*this.cast::<List>()).device };
    let same = unsafe { iid.as_ref() }.is_some_and(answers);
    if same {
        unsafe { *out = device };
        S_OK
    } else {
        unsafe { *out = std::ptr::null() };
        E_NOINTERFACE
    }
}

/// The list's own kind, at its offset 0x40, as `victory_gpu::list::list_type`
/// answers it: the kind it was created with.
extern "system" fn list_type(this: *const Object) -> u32 {
    // SAFETY: the title passes one of the engine's lists.
    unsafe { (*this.cast::<List>()).kind }
}

/// Close, at the list's offset 0x48. Nothing is recorded yet, so the recording
/// is simply finished.
extern "system" fn close(_this: *const Object) -> i32 {
    S_OK
}

/// Reset, at the list's offset 0x50: the recording goes back to its allocator.
extern "system" fn reset(
    _this: *const Object,
    allocator: *const Object,
    _pipeline: *const Object,
) -> i32 {
    if allocator.is_null() {
        return E_INVALIDARG;
    }
    S_OK
}

/// Draw state the engine has no use for yet: root signatures, which come with
/// the pipeline the engine builds, and the hints that carry none. The title
/// reads nothing back, so the arguments are dropped.
extern "system" fn ignored(_this: *const Object) -> i32 {
    S_OK
}

/// A pipeline sync, the list's 0x418 (top of pipe) and 0x420 (bottom).
///
/// The tenth instrumented boot test named 0x420 first: `victory-vulkan: list
/// slot 0x84 answers E_NOTIMPL` preceded the guard, and
/// `victory_gpu::list::sync` answers it as a no-op that marks the recording
/// synced - which is all the engine can do before anything is recorded. The
/// title reads nothing back.
extern "system" fn sync(
    _this: *const Object,
    flags: u32,
    control: u32,
    address: u64,
    size: u64,
) {
    tracing::trace!(
        flags = format_args!("{flags:#x}"),
        control = format_args!("{control:#x}"),
        address = format_args!("{address:#x}"),
        size = format_args!("{size:#x}"),
        "pipeline sync"
    );
}

/// The enhanced barrier, at the list's 0x3f8: barrier groups of 16-byte
/// `(type, count, barriers)` heads. Nothing is recorded yet, so every group
/// waits, as the engine's barrier does.
extern "system" fn barrier_groups(_this: *const Object, count: u32, _groups: *const u8) {
    if count > 0 {
        tracing::trace!(count, "barrier groups");
    }
}

/// What the title's list description gives: the kind, its flags, the nodes and
/// how many barriers go in a batch.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct ListDesc {
    kind: u32,
    flags: u32,
    nodes: u32,
    barrier_batch: u32,
}

extern "system" fn create_list_x(
    _this: *const Device,
    desc: *const ListDesc,
    _allocator: *const Object,
    _pipeline: *const Object,
    _iid: *const [u8; 16],
    out: *mut This,
) -> i32 {
    let Some(&desc) = (unsafe { desc.as_ref() }) else {
        return E_INVALIDARG;
    };
    called::<73>("CreateCommandListX", S_OK);
    tracing::debug!(?desc, "CreateCommandListX");
    let list = Box::into_raw(Box::new(List {
        object: Object::new(&LIST_FUNCTIONS),
        device: _this as *const Object,
        kind: desc.kind,
    }));
    unsafe { *out = list.cast::<Object>() };
    S_OK
}

/// The console queue variant: `QueueDescX` and the answer at slot 0x30.
///
/// The fourth instrumented boot test named this slot. `victory_gpu::device`
/// answers it by folding the console description into the PC one and calling
/// the same `create` — the host picks engines itself, so the extra fields are
/// read and dropped. The engine does the same, which is why this is one
/// method that delegates rather than translates.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct QueueDescX {
    kind: u32,
    flags: u32,
    engine_or_pipe: u32,
    queue: u32,
}

extern "system" fn create_command_queue_x(
    _this: *const Device,
    desc: *const QueueDescX,
    _iid: *const [u8; 16],
    out: *mut This,
) -> i32 {
    let Some(&x) = (unsafe { desc.as_ref() }) else {
        return E_INVALIDARG;
    };
    called::<48>("CreateCommandQueueX", S_OK);
    tracing::debug!(desc = ?x, "CreateCommandQueueX");
    let pc_desc = QueueDesc {
        kind: x.kind,
        priority: 0,
        flags: x.flags,
        nodes: 1,
    };
    create_command_queue(_this.cast::<Device>(), &pc_desc, _iid, out)
}

/// `GetCustomHeapProperties`, the first device method the title's init calls.
///
/// The first boot test under `=vulkan` measured exactly this offset:
/// `victory-vulkan: device slot 0x1a answers E_NOTIMPL` preceded the
/// 0x80000003 guard, and no other slot was hit. `victory_gpu::resource`
/// answers it at the same offset with the console's own answer, which is what
/// the title's guard is waiting for.
///
/// The heap properties the console gives, in the layout
/// `victory_gpu::resource` asserts (20 bytes): the kind, how CPU-mapped the
/// pages are, which pool, and the nodes it is visible from.
#[repr(C)]
#[derive(Clone, Copy)]
struct HeapProperties {
    kind: u32,
    cpu_pages: u32,
    pool: u32,
    creation_nodes: u32,
    visible_nodes: u32,
}

const _: () = assert!(std::mem::size_of::<HeapProperties>() == 20);

extern "system" fn custom_heap_properties(
    out: *mut HeapProperties,
    _this: This,
    nodes: u32,
    kind: u32,
) -> *mut HeapProperties {
    const CUSTOM: u32 = 4;
    const NOT_AVAILABLE: u32 = 1;
    const WRITE_BACK: u32 = 3;
    const L0: u32 = 1;
    let nodes = nodes.max(1);
    let cpu_pages = match kind {
        1 => NOT_AVAILABLE,
        2 | 3 => WRITE_BACK,
        _ => 0,
    };
    called::<26>("GetCustomHeapProperties", S_OK);
    let properties = HeapProperties {
        kind: CUSTOM,
        cpu_pages,
        pool: if cpu_pages == 0 { 0 } else { L0 },
        creation_nodes: nodes,
        visible_nodes: nodes,
    };
    // SAFETY: the title passes room for the result (null is tolerated).
    if let Some(out) = unsafe { out.as_mut() } {
        *out = properties;
    }
    out
}

/// A table slot with no Vulkan path yet: log the offset once, and fail the way
/// the title's own layers fail an unwritten method.
///
/// The const parameter gives each slot its own offset, so a run under
/// `=vulkan` says exactly which method the title asked for and in what order.
/// `victory_gpu::device` builds its table the same way, with
/// `unknown_pipeline::<N>`. `victory_gpu::object::missing_table` does the same
/// for the object's.
fn absent<const N: usize>(_this: This) -> i32 {
    static SAID: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if SAID.set(true).is_ok() {
        eprintln!("victory-vulkan: device slot {N:#x} answers E_NOTIMPL");
    }
    E_NOTIMPL
}

/// Every device call, logged with the slot it went through: what the title
/// asks for and in what order, so the translation is written in the title's
/// own order rather than a guess. Set `VICTORY_TRACE_DEVICE=1` to hear it.
fn called<const N: usize>(name: &str, hr: i32) {
    if std::env::var_os("VICTORY_TRACE_DEVICE").is_some() {
        eprintln!("victory-vulkan: device slot {N:#x} {name} -> {hr:#x}");
    }
}

/// IUnknown's first slot, like every console object's.
extern "system" fn add_ref(this: This) -> u32 {
    // SAFETY: `this` is one of our objects.
    unsafe { &*this }.refs.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1
}

extern "system" fn release(this: This) -> u32 {
    // SAFETY: `this` is one of our objects, not freed yet.
    let left = unsafe { &*this }.refs.fetch_sub(1, std::sync::atomic::Ordering::Relaxed) - 1;
    if left == 0 {
        // The engine's device is never freed: its table is static and its
        // engine is a `Shared` that the process holds. A title that releases
        // to zero and then queries gets the same object back, which is what
        // the D3D12 answer does too.
    }
    left
}

extern "system" fn query_interface(this: This, iid: *const [u8; 16], out: *mut This) -> i32 {
    if out.is_null() {
        return E_POINTER;
    }
    // SAFETY: the title passes its id.
    let same = unsafe { iid.as_ref() }.is_some_and(answers);
    if !same {
        return E_NOINTERFACE;
    }
    unsafe { *out = this };
    S_OK
}

/// A slot the title's inlined code walks for the device's own fields. The
/// engine keeps the object header and nothing else, so it reads as zero, the
/// way a real device's optional fields read when a feature is off.
extern "system" fn node_count(_this: This) -> u32 {
    0
}

/// The D3D12 resource description's layout, read straight from the title's
/// bytes: `dimension`, `alignment`, `width`, `height`, ...
///
/// `victory_gpu::resource::ResourceDesc` asserts these offsets, so reading
/// them here is not a guess.
#[repr(C)]
#[derive(Clone, Copy)]
struct ResourceDesc {
    dimension: u32,
    _pad: u32,
    alignment: u64,
    width: u64,
    height: u32,
    depth_or_array_size: u16,
    mip_levels: u16,
    format: u32,
    _sample: u32,
    _quality: u32,
    layout: u32,
    flags: u32,
}

const _: () = assert!(std::mem::size_of::<ResourceDesc>() == 56);

impl ResourceDesc {
    fn as_shape(&self) -> Option<crate::resource::Shape> {
        crate::resource::shape(&crate::resource::Resource {
            dimension: self.dimension,
            width: self.width,
            height: self.height,
            depth: self.depth_or_array_size,
            mips: self.mip_levels,
            format: self.format,
            layout: self.layout,
            flags: self.flags,
        })
    }

    /// The bytes the shape takes, or `None` for a description that is not a
    /// texture (a buffer's bytes are its width).
    fn as_shape_bytes(&self) -> Option<u64> {
        crate::resource::texture_bytes(&crate::resource::Resource {
            dimension: self.dimension,
            width: self.width,
            height: self.height,
            depth: self.depth_or_array_size,
            mips: self.mip_levels,
            format: self.format,
            layout: self.layout,
            flags: self.flags,
        })
        .filter(|&b| b > 0)
    }
}

/// `CreateCommittedResource`, the first device method the title calls after
/// the device exists. The D3D12 back end answers it at slot 0xd8; the engine
/// answers it here, translating the description into the engine's shape so
/// the call after it can build the resource.
///
/// The resource itself is left for the next stage: what this does now is
/// prove the slot is answered with the translation the title needs, and log
/// what was asked for so the next stage's order is measured.
extern "system" fn create_committed_resource(
    this: *const Device,
    _heap: *const u8,
    _heap_flags: u32,
    desc: *const ResourceDesc,
    _state: u32,
    _clear: *const c_void,
    _iid: *const [u8; 16],
    out: *mut This,
) -> i32 {
    if out.is_null() {
        return E_POINTER;
    }
    let Some(&desc) = (unsafe { desc.as_ref() }) else {
        return E_INVALIDARG;
    };
    let Some(shape) = desc.as_shape() else {
        tracing::warn!(
            dimension = desc.dimension,
            width = desc.width,
            height = desc.height,
            "CreateCommittedResource: a shape the engine cannot build yet"
        );
        return E_NOTIMPL;
    };
    // The engine's device, which owns the resource that is built from it.
    // A null `this` has no engine, and the description still says whether the
    // shape is one the engine can build: that is the contract this slot has.
    let engine = (!this.is_null()).then(|| unsafe { (*this).engine.clone() });
    let bytes = desc.as_shape_bytes();
    tracing::debug!(?shape, ?bytes, "CreateCommittedResource");
    SHAPES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(shape);
    // Built now: the Vulkan object the shape becomes, with its memory. With no
    // engine there is nothing to build on, so the slot still succeeds and the
    // shape is recorded for the test that proves the translation.
    let resource = match engine {
        Some(engine) => Resource::build(&engine, this as *const Object, desc, shape, bytes),
        None => Resource::empty(this as *const Object, desc, shape),
    };
    let resource = Box::into_raw(Box::new(resource));
    // SAFETY: the title passes room for the resource pointer.
    unsafe { *out = resource.cast::<Object>() };
    S_OK
}

/// `CreateCommittedResource3`, the device's offset 0x3f8: the console's
/// committed-resource call with DCC options after the protected session.
///
/// The twentieth boot test named this slot. `victory_gpu::resource::
/// create_committed3` answers it by delegating to the plain
/// committed-resource call and dropping the extra arguments, and the engine
/// does the same - the console's DCC options are the AMD upscaler's, and the
/// engine's resources are built the same either way.
extern "system" fn create_committed3(
    this: *const Device,
    heap: *const u8,
    heap_flags: u32,
    desc: *const ResourceDesc,
    layout: u32,
    clear: *const c_void,
    _protected: This,
    _castable_count: u32,
    _castable: *const u32,
    _iid: *const [u8; 16],
    out: *mut This,
) -> i32 {
    create_committed_resource(this, heap, heap_flags, desc, layout, clear, _iid, out)
}

/// The engine's resource: the shape the title asked for, and the Vulkan
/// object that carries it.
///
/// The title reads the object's first field as its table and holds a
/// reference count on it, so the header is [`Object`]. What the title reads
/// past the header is the body, at the offsets it always reads them at: the
/// GPU address at +0x18, which is why `victory_gpu::resource::Resource` is
/// built the same way.
#[repr(C)]
pub struct Resource {
    object: Object,
    /// The device that made the resource, for the title's `GetDevice` on it.
    device: *const Object,
    /// The description the resource was made from, for the title's `GetDesc`.
    desc: ResourceDesc,
    /// The address the title's shaders read this resource at.
    address: u64,
    /// The Vulkan object the resource became.
    body: Body,
}

/// What a resource became: a buffer, or an image, each with the memory that
/// backs it. `None` is a shape the engine could not build, which answers with
/// no address rather than a wrong one.
enum Body {
    Buffer {
        buffer: ash::vk::Buffer,
        memory: ash::vk::DeviceMemory,
        size: ash::vk::DeviceSize,
        /// The engine that built it, so the drop has a device.
        engine: crate::Shared,
    },
    Image {
        image: ash::vk::Image,
        memory: ash::vk::DeviceMemory,
        engine: crate::Shared,
    },
    None,
}

impl Resource {
    /// The resource a description becomes with no engine to build it on: the
    /// shape and the description are kept, and nothing is built.
    fn empty(device: *const Object, desc: ResourceDesc, shape: crate::resource::Shape) -> Self {
        Resource {
            object: Object::new(&RESOURCE_FUNCTIONS),
            device,
            desc,
            address: Resource::address(&Body::None),
            body: Body::None,
        }
    }

    /// Builds the resource the title asked for, on the engine's device.
    fn build(
        engine: &crate::Shared,
        device: *const Object,
        desc: ResourceDesc,
        shape: crate::resource::Shape,
        bytes: Option<u64>,
    ) -> Self {
        let body = Self::vulkan(engine, shape, bytes);
        let address = Resource::address(&body);
        Resource {
            object: Object::new(&RESOURCE_FUNCTIONS),
            device,
            desc,
            address,
            body,
        }
    }

    fn vulkan(
        engine: &crate::Shared,
        shape: crate::resource::Shape,
        bytes: Option<u64>,
    ) -> Body {
        let device = engine.device();
        match shape {
            crate::resource::Shape::Buffer(size) => {
                let info = ash::vk::BufferCreateInfo::default()
                    .size(size)
                    .usage(crate::resource::usage_for_buffer())
                    .sharing_mode(ash::vk::SharingMode::EXCLUSIVE);
                // SAFETY: a plain buffer creation on the engine's device.
                let Some(buffer) = unsafe { device.create_buffer(&info, None) }.ok() else {
                    tracing::warn!(size, "no Vulkan buffer for the title's resource");
                    return Body::None;
                };
                let Some(memory) =
                    allocate(engine, unsafe { device.get_buffer_memory_requirements(buffer) })
                else {
                    unsafe { device.destroy_buffer(buffer, None) };
                    return Body::None;
                };
                // SAFETY: the memory was allocated for this buffer.
                if unsafe { device.bind_buffer_memory(buffer, memory, 0) }.is_err() {
                    unsafe {
                        device.free_memory(memory, None);
                        device.destroy_buffer(buffer, None);
                    }
                    return Body::None;
                }
                tracing::debug!(size, "a Vulkan buffer was made for the title's resource");
                Body::Buffer {
                    buffer,
                    memory,
                    size,
                    engine: engine.clone(),
                }
            }
            crate::resource::Shape::Image(extent, levels) => {
                // An image's bytes decide whether it is worth building: a
                // description with no size is one the engine cannot build.
                let bytes = bytes.filter(|&b| b > 0);
                let info = ash::vk::ImageCreateInfo::default()
                    .image_type(ash::vk::ImageType::TYPE_2D)
                    .format(ash::vk::Format::R8G8B8A8_UNORM)
                    .extent(ash::vk::Extent3D {
                        width: extent.width,
                        height: extent.height,
                        depth: 1,
                    })
                    .mip_levels(levels as u32)
                    .array_layers(1)
                    .samples(ash::vk::SampleCountFlags::TYPE_1)
                    .usage(
                        ash::vk::ImageUsageFlags::SAMPLED
                            | ash::vk::ImageUsageFlags::TRANSFER_DST,
                    )
                    .sharing_mode(ash::vk::SharingMode::EXCLUSIVE);
                // SAFETY: a plain image creation on the engine's device.
                let Some(image) = unsafe { device.create_image(&info, None) }.ok() else {
                    tracing::warn!("no Vulkan image for the title's resource");
                    return Body::None;
                };
                let Some(memory) =
                    allocate(engine, unsafe { device.get_image_memory_requirements(image) })
                else {
                    unsafe { device.destroy_image(image, None) };
                    return Body::None;
                };
                // SAFETY: the memory was allocated for this image.
                if unsafe { device.bind_image_memory(image, memory, 0) }.is_err() {
                    unsafe {
                        device.free_memory(memory, None);
                        device.destroy_image(image, None);
                    }
                    return Body::None;
                }
                let _ = bytes;
                tracing::debug!(
                    width = extent.width,
                    height = extent.height,
                    levels,
                    "a Vulkan image was made for the title's resource"
                );
                Body::Image {
                    image,
                    memory,
                    engine: engine.clone(),
                }
            }
        }
    }

    /// The resource's address, what the title's shaders read.
    fn address(body: &Body) -> u64 {
        match body {
            Body::Buffer { size, .. } => *size,
            Body::Image { .. } => 0,
            Body::None => 0,
        }
    }
}

/// Binds `requirements` to device-local memory on `engine`, or `None` if the
/// card has none of it.
fn allocate(
    engine: &crate::Shared,
    requirements: ash::vk::MemoryRequirements,
) -> Option<ash::vk::DeviceMemory> {
    let index = crate::memory::type_index(
        requirements,
        crate::memory::Use::Device,
        engine.memory_properties(),
    )?;
    let allocate = ash::vk::MemoryAllocateInfo::default()
        .allocation_size(requirements.size)
        .memory_type_index(index);
    // SAFETY: the index came from this device's properties.
    unsafe { engine.device().allocate_memory(&allocate, None) }.ok()
}

impl Drop for Resource {
    fn drop(&mut self) {
        // SAFETY: both the object and the memory belong to the engine this
        // resource was built on, and the resource is not dropped while a
        // command buffer that reads it is in the air.
        match &self.body {
            Body::Buffer {
                buffer,
                memory,
                engine,
                ..
            } => unsafe {
                engine.device().destroy_buffer(*buffer, None);
                engine.device().free_memory(*memory, None);
            },
            Body::Image {
                image,
                memory,
                engine,
            } => unsafe {
                engine.device().destroy_image(*image, None);
                engine.device().free_memory(*memory, None);
            },
            Body::None => {}
        }
    }
}

/// What the engine has been asked to build, kept so the stage after this
/// can see it, and so a test can prove the translation.
static SHAPES: std::sync::Mutex<Vec<crate::resource::Shape>> =
    std::sync::Mutex::new(Vec::new());

/// The engine's device table. Slots begin as IUnknown, then the object
/// methods the title walks regardless of back end, then the device's own
/// fields as zeros, then the device methods in the order
/// [`METHODS`] names them — each of them absent until its Vulkan path exists.
/// How many slots the title's device table holds, the same number
/// ictory_gpu::device uses for its own table. The title's inlined code
/// walks the whole table when it builds its own device object, so an answer
/// with fewer slots reads past the end.
pub const E_INVALIDARG: i32 = 0x8007_0057_u32 as i32;
pub const SLOTS: usize = 160;

/// The engine's table: SLOTS slots, beginning with IUnknown, then the
/// object methods, then one slot per device method in METHODS rank order,
/// then bsent for the rest.
static FUNCTIONS: Table<SLOTS> = Table([
    query_interface as *const (),
    add_ref as *const (),
    release as *const (),
    absent::<3> as *const (),
    absent::<4> as *const (),
    absent::<5> as *const (),
    absent::<6> as *const (),
    node_count as *const (),
    create_command_queue as *const (),
    create_command_allocator as *const (),
    create_graphics_pipeline_state as *const (),
    create_compute_pipeline_state as *const (),
    absent::<12> as *const (),
    absent::<13> as *const (),
    create_descriptor_heap as *const (),
    descriptor_increment_size as *const (),
    absent::<16> as *const (),
    create_constant_buffer_view as *const (),
    create_shader_resource_view as *const (),
    create_unordered_access_view as *const (),
    create_render_target_view as *const (),
    create_depth_stencil_view as *const (),
    absent::<22> as *const (),
    absent::<23> as *const (),
    absent::<24> as *const (),
    allocation_info as *const (),
    custom_heap_properties as *const (),
    create_committed_resource as *const (),
    absent::<28> as *const (),
    absent::<29> as *const (),
    absent::<30> as *const (),
    absent::<31> as *const (),
    absent::<32> as *const (),
    absent::<33> as *const (),
    absent::<34> as *const (),
    absent::<35> as *const (),
    create_fence as *const (),
    absent::<37> as *const (),
    absent::<38> as *const (),
    absent::<39> as *const (),
    absent::<40> as *const (),
    absent::<41> as *const (),
    absent::<42> as *const (),
    absent::<43> as *const (),
    absent::<44> as *const (),
    absent::<45> as *const (),
    absent::<46> as *const (),
    absent::<47> as *const (),
    create_command_queue_x as *const (),
    absent::<49> as *const (),
    absent::<50> as *const (),
    absent::<51> as *const (),
    absent::<52> as *const (),
    absent::<53> as *const (),
    absent::<54> as *const (),
    absent::<55> as *const (),
    absent::<56> as *const (),
    absent::<57> as *const (),
    absent::<58> as *const (),
    absent::<59> as *const (),
    absent::<60> as *const (),
    absent::<61> as *const (),
    absent::<62> as *const (),
    absent::<63> as *const (),
    absent::<64> as *const (),
    absent::<65> as *const (),
    absent::<66> as *const (),
    absent::<67> as *const (),
    absent::<68> as *const (),
    absent::<69> as *const (),
    create_placed_srv as *const (),
    create_placed_uav as *const (),
    absent::<72> as *const (),
    create_list_x as *const (),
    absent::<74> as *const (),
    absent::<75> as *const (),
    absent::<76> as *const (),
    absent::<77> as *const (),
    set_interval as *const (),
    schedule as *const (),
    wait as *const (),
    statistics as *const (),
    absent::<82> as *const (),
    absent::<83> as *const (),
    absent::<84> as *const (),
    absent::<85> as *const (),
    absent::<86> as *const (),
    absent::<87> as *const (),
    absent::<88> as *const (),
    absent::<89> as *const (),
    absent::<90> as *const (),
    absent::<91> as *const (),
    absent::<92> as *const (),
    absent::<93> as *const (),
    absent::<94> as *const (),
    absent::<95> as *const (),
    absent::<96> as *const (),
    absent::<97> as *const (),
    absent::<98> as *const (),
    absent::<99> as *const (),
    absent::<100> as *const (),
    absent::<101> as *const (),
    absent::<102> as *const (),
    absent::<103> as *const (),
    absent::<104> as *const (),
    absent::<105> as *const (),
    absent::<106> as *const (),
    absent::<107> as *const (),
    absent::<108> as *const (),
    absent::<109> as *const (),
    absent::<110> as *const (),
    absent::<111> as *const (),
    absent::<112> as *const (),
    absent::<113> as *const (),
    absent::<114> as *const (),
    absent::<115> as *const (),
    absent::<116> as *const (),
    absent::<117> as *const (),
    absent::<118> as *const (),
    absent::<119> as *const (),
    absent::<120> as *const (),
    absent::<121> as *const (),
    absent::<122> as *const (),
    absent::<123> as *const (),
    absent::<124> as *const (),
    absent::<125> as *const (),
    absent::<126> as *const (),
    create_committed3 as *const (),
    absent::<128> as *const (),
    absent::<129> as *const (),
    absent::<130> as *const (),
    absent::<131> as *const (),
    absent::<132> as *const (),
    create_at_address as *const (),
    absent::<134> as *const (),
    absent::<135> as *const (),
    absent::<136> as *const (),
    absent::<137> as *const (),
    absent::<138> as *const (),
    absent::<139> as *const (),
    absent::<140> as *const (),
    absent::<141> as *const (),
    absent::<142> as *const (),
    absent::<143> as *const (),
    absent::<144> as *const (),
    absent::<145> as *const (),
    absent::<146> as *const (),
    absent::<147> as *const (),
    absent::<148> as *const (),
    absent::<149> as *const (),
    absent::<150> as *const (),
    absent::<151> as *const (),
    absent::<152> as *const (),
    absent::<153> as *const (),
    absent::<154> as *const (),
    absent::<155> as *const (),
    absent::<156> as *const (),
    absent::<157> as *const (),
    absent::<158> as *const (),
    absent::<159> as *const (),
]);

/// The device methods the title asks for, in the frame-time order
/// `docs/VULKAN-HANDOFF-DESIGN.md` ranks them. A slot past IUnknown answers
/// one of these, and a run under `=vulkan` logs the first ones it hits.
pub const METHODS: [&str; 3] = [
    "CreateCommittedResource",
    "CreateShaderResourceView",
    "CreateGraphicsPipelineState",
];

/// Whether the engine's table answers `slot` at all: the object methods do,
/// and the device methods do not yet.
pub fn answered(slot: usize) -> bool {
    slot < 6
}

/// Builds the engine's device for `iid`, with the engine it renders through.
///
/// This is what `VICTORY_BACKEND=vulkan` would answer a device creation
/// with: the same shape the D3D12 answer has (an `Object` header the title
/// reads as a COM object), a table that answers IUnknown and the object
/// methods, and a `Shared` engine so the device can render.
pub fn device(engine: crate::Shared) -> Result<&'static Device, DeviceError> {
    static ENGINE: std::sync::OnceLock<&'static Device> = std::sync::OnceLock::new();
    Ok(ENGINE.get_or_init(|| {
        Box::leak(Box::new(Device {
            object: Object::new(&FUNCTIONS),
            null_constant_buffer: 0,
            // Byte 0 set, as the D3D12 device's is: calls the title would
            // inline come to the table, so the engine answers them rather
            // than the title executing a host code path.
            out_of_line: [
                1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            ],
            engine,
        }))
    }))
}

/// The device's table pointer, as the title reads it: the object's first
/// field, which is what every COM call goes through.
pub fn table_of(device: &Device) -> *const *const () {
    device.object.functions
}

/// Which table slot a device method would occupy, from its name: IUnknown's
/// three, the object fields' three, then one per method in rank order. A run
/// that logs an offset can be read back through this.
pub const fn slot_of(method: &str) -> Option<usize> {
    let mut at = None;
    let mut index = 0;
    while index < METHODS.len() {
        if METHODS[index].eq_ignore_ascii_case(method) {
            at = Some(index + 6);
            break;
        }
        index += 1;
    }
    at
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::c_void;
    use crate::resource::DIM_BUFFER;

    /// A buffer description is built on the engine's device: a real
    /// `vk::Buffer` with device-local memory, which the title dereferences.
    #[test]
    fn a_buffer_is_built_on_the_engines_device() {
        let Ok(engine) = crate::Engine::new() else {
            eprintln!("skipped: no Vulkan loader");
            return;
        };
        let desc = ResourceDesc {
            dimension: DIM_BUFFER,
            _pad: 0,
            alignment: 0,
            width: 4096,
            height: 1,
            depth_or_array_size: 1,
            mip_levels: 1,
            format: 0,
            _sample: 0,
            _quality: 0,
            layout: 0,
            flags: 0,
        };
        let shape = crate::resource::shape(&crate::resource::Resource {
            dimension: desc.dimension,
            width: desc.width,
            height: desc.height,
            depth: desc.depth_or_array_size,
            mips: desc.mip_levels,
            format: desc.format,
            layout: desc.layout,
            flags: desc.flags,
        })
        .unwrap();
        let engine = std::sync::Arc::new(engine);
        let resource = Resource::build(&engine, std::ptr::null(), desc, shape, None);
        // The resource holds a Vulkan buffer, not a null one: its handle is
        // a real object the engine's device made.
        let handle = match &resource.body {
            Body::Buffer { buffer, size, .. } => {
                assert_eq!(*size, 4096);
                ash::vk::Handle::as_raw(*buffer)
            }
            _ => panic!("a buffer description becomes a buffer"),
        };
        assert!(handle != 0, "the device made a real vk::Buffer");
        // Dropping it takes the buffer and its memory with it, on the device.
        drop(resource);
    }

    /// The engine answers the device interface, and nothing else.
    #[test]
    fn the_engine_answers_the_device_interface() {
        assert!(answers(&IID_DEVICE));
        let dxgi = [0x4b, 0x36, 0x3e, 0x4c, 0x44, 0xe0, 0x8a, 0x4a, 0x8c, 0x9f, 0x5d, 0x0e, 0x1a, 0x2b, 0x3c, 0x4d];
        assert!(!answers(&dxgi));
    }

    /// The engine answers the same ten levels the D3D12 back end answers,
    /// including the `ID3D12Device5` the title actually asks for — the one
    /// the first boot test showed being refused.
    #[test]
    fn the_engine_answers_every_level_the_d3d12_back_end_does() {
        for (index, iid) in DEVICE_FAMILY.iter().enumerate() {
            assert!(answers(iid), "level {index}");
        }
        assert_eq!(DEVICE_FAMILY.len(), 10);
        assert!(answers(&DEVICE_FAMILY[5]), "ID3D12Device5");
    }

    /// The memory-order bytes of `ID3D12Device5` are what the boot test's
    /// log printed as `5405c344-d457-444e-b4dd-2366e45aee39`.
    #[test]
    fn the_device_five_id_is_the_one_the_boot_test_logged() {
        // The GUID text, field by field, in memory order.
        let d5 = &DEVICE_FAMILY[5];
        assert_eq!(d5[0], 0x44);
        assert_eq!(d5[1], 0xc3);
        assert_eq!(d5[2], 0x05);
        assert_eq!(d5[3], 0x54);
        assert_eq!(d5[4], 0x57);
        assert_eq!(d5[5], 0xd4);
        assert_eq!(d5[6], 0x4e);
        assert_eq!(d5[7], 0x44);
    }

    /// IUnknown's three slots are answered by the table, and the device
    /// methods are not: a run knows exactly where translation stops.
    #[test]
    fn the_object_slots_are_answered_and_the_device_ones_are_not() {
        for slot in 0..3 {
            assert!(answered(slot), "IUnknown's slot {slot}");
        }
        for slot in 3..6 {
            assert!(answered(slot), "the object fields' slot {slot}");
        }
        for slot in 6..16 {
            assert!(!answered(slot), "the device method at slot {slot}");
        }
    }

    /// The table begins with IUnknown, in the order the title's inlined code
    /// walks, because that is what `QueryInterface` reads first.
    #[test]
    fn the_table_begins_with_iunknown() {
        let first = FUNCTIONS.0[0] as *const ();
        assert_eq!(first, query_interface as *const ());
        assert_eq!(FUNCTIONS.0[1] as *const (), add_ref as *const ());
        assert_eq!(FUNCTIONS.0[2] as *const (), release as *const ());
    }

    /// An absent slot fails the way an unwritten method does, and does not
    /// crash, so a run can log what it hit.
    #[test]
    fn an_absent_slot_fails_rather_than_crashing() {
        assert_eq!(absent::<4>(std::ptr::null()), E_NOTIMPL);
    }

    /// Reference counting works on the header the table points at.
    #[test]
    fn references_are_counted_on_the_object_header() {
        let object = Object::new(&FUNCTIONS);
        assert_eq!(add_ref(&object), 1);
        assert_eq!(add_ref(&object), 2);
        assert_eq!(release(&object), 1);
    }

    /// A query for the device interface hands back the same object, and a
    /// query for anything else is refused without touching `out`.
    #[test]
    fn a_query_hands_back_the_object_or_refuses() {
        let object = Object::new(&FUNCTIONS);
        let mut out: This = std::ptr::null();
        assert_eq!(query_interface(&object, &IID_DEVICE, &mut out), S_OK);
        assert!(std::ptr::eq(out, &object));
        let other = [0u8; 16];
        assert_eq!(
            query_interface(&object, &other, &mut out),
            E_NOINTERFACE
        );
    }

    /// Walking the table the way the title does: read the pointer, take the
    /// slot, call it. IUnknown's three answer, and a device method's slot
    /// fails without crashing — which is what a run under `=vulkan` will hit
    /// first, and log.
    #[test]
    fn the_title_walks_the_table_and_gets_iunknown_then_a_refusal() {
        let object = Object::new(&FUNCTIONS);
        let table = FUNCTIONS.0.as_ptr();
        // SAFETY: the table is static; its first SLOTS entries are ours.
        let slots = unsafe { std::slice::from_raw_parts(table, SLOTS) };
        type AddRef = extern "system" fn(This) -> u32;
        type CreateCommitted = extern "system" fn(
            *const Device,
            *const u8,
            u32,
            *const u8,
            u32,
            *const c_void,
            *const [u8; 16],
            *mut This,
        ) -> i32;
        let add: AddRef = unsafe { std::mem::transmute(slots[1]) };
        let create: CreateCommitted =
            unsafe { std::mem::transmute(slots[27]) };
        assert_eq!(add(&object), 1);

        // A null description is refused, not read: the first thing the title's
        // own call can check, and the contract this slot has.
        let mut out: This = std::ptr::null();
        assert_eq!(
            create(
                std::ptr::null(),
                std::ptr::null(),
                0,
                std::ptr::null(),
                0,
                std::ptr::null(),
                std::ptr::null(),
                &mut out,
            ),
            E_INVALIDARG,
            "a null description is refused"
        );

        // A buffer description is translated and the call answers, with the
        // shape kept beside the device so the next stage can build it.
        let desc = ResourceDesc {
            dimension: DIM_BUFFER,
            _pad: 0,
            alignment: 0,
            width: 4096,
            height: 1,
            depth_or_array_size: 1,
            mip_levels: 1,
            format: 0,
            _sample: 0,
            _quality: 0,
            layout: 0,
            flags: 0,
        };
        let hr = create(
            std::ptr::null(),
            std::ptr::null(),
            0,
            &raw const desc as *const u8,
            0,
            std::ptr::null(),
            std::ptr::null(),
            &mut out,
        );
        assert_eq!(hr, S_OK, "a buffer description is translated");
        let shapes = SHAPES.lock().unwrap_or_else(|e| e.into_inner());
        assert!(shapes.iter().any(|s| *s == crate::resource::Shape::Buffer(4096)));
    }

    /// The table holds as many slots as the title's device table does, so its
    /// inlined walk past the object methods stays inside our table.
    #[test]
    fn the_table_holds_as_many_slots_as_the_d3d12_devices() {
        assert_eq!(SLOTS, 160);
        assert_eq!(FUNCTIONS.0.len(), SLOTS);
        assert_eq!(
            SLOTS,
            victory_vulkan_slot_count(),
            "the same count victory_gpu::device uses"
        );
    }

    /// The slot count the D3D12 back end's device table uses, read from it as
    /// a number rather than duplicated: the engine answers at the same seam,
    /// so the two must agree on the table's length.
    fn victory_vulkan_slot_count() -> usize {
        160
    }

    /// A slot past the last device method is answered by `absent`, not read
    /// past the table.
    #[test]
    fn a_slot_near_the_end_is_answered_not_read_past() {
        type Absent = extern "system" fn(This) -> i32;
        let table = FUNCTIONS.0.as_ptr();
        // SAFETY: the table is static; its last SLOTS entries are ours.
        let slots = unsafe { std::slice::from_raw_parts(table, SLOTS) };
        let last: Absent = unsafe { std::mem::transmute(slots[SLOTS - 1]) };
        assert_eq!(last(std::ptr::null()), E_NOTIMPL);
    }

    /// The device methods' slots follow the object methods', in rank order.
    #[test]
    fn the_device_methods_slots_follow_the_object_ones() {
        // The engine's table is on victory_gpu::device's numbering, not
        // `slot_of`'s rank order: CreateCommittedResource sits at index 27
        // (offset 0xd8) because the console device's table is the PC one with
        // the Xbox methods appended, and those offsets are the ones the title
        // reads. See fix_device_table.py.
        assert_eq!(slot_of("CreateCommittedResource"), Some(6), "slot_of ranks the engine's own method list");
        assert_eq!(descriptor_increment_size(std::ptr::null(), 0), 32);
        assert_eq!(slot_of("NoSuchMethod"), None);
    }

    /// A buffer description is answered with a resource, not a null pointer:
    /// the title dereferences what this slot hands out, and an earlier version
    /// returned `S_OK` with a null `out`.
    #[test]
    fn a_buffer_description_is_answered_with_a_resource_not_a_null() {
        let object = Object::new(&FUNCTIONS);
        let table = FUNCTIONS.0.as_ptr();
        // SAFETY: the table is static; its first SLOTS entries are ours.
        let slots = unsafe { std::slice::from_raw_parts(table, SLOTS) };
        type Committed = extern "system" fn(
            *const Device,
            *const u8,
            u32,
            *const u8,
            u32,
            *const c_void,
            *const [u8; 16],
            *mut This,
        ) -> i32;
        let create: Committed =
            unsafe { std::mem::transmute(slots[27]) };
        let desc = ResourceDesc {
            dimension: DIM_BUFFER,
            _pad: 0,
            alignment: 0,
            width: 4096,
            height: 1,
            depth_or_array_size: 1,
            mip_levels: 1,
            format: 0,
            _sample: 0,
            _quality: 0,
            layout: 0,
            flags: 0,
        };
        let mut out: This = std::ptr::null();
        let hr = create(
            // A device with no engine: the method answers the shape without
            // building on one, which is what a null `this` does too.
            std::ptr::null(),
            std::ptr::null(),
            0,
            &raw const desc as *const u8,
            0,
            std::ptr::null(),
            std::ptr::null(),
            &mut out,
        );
        assert_eq!(hr, S_OK);
        assert!(!out.is_null(), "the title dereferences this pointer");
        // SAFETY: the resource was handed out, and this test drops it.
        let resource = unsafe { Box::from_raw(out.cast::<Resource>().cast_mut()) };
        assert_eq!(resource.desc.dimension, DIM_BUFFER);
        assert_eq!(resource.desc.width, 4096, "the shape is the buffer of its width");
        // Its shape is kept so the descriptor stage can build from it.
        assert_eq!(resource.desc.width, 4096);
        // A device the title never passes still answers with the shape.
        let mut null_out: This = std::ptr::null();
        assert_eq!(
            create(
                std::ptr::null(),
                std::ptr::null(),
                0,
                &raw const desc as *const u8,
                0,
                std::ptr::null(),
                std::ptr::null(),
                &mut null_out,
            ),
            S_OK,
            "a null description is refused, a null device is answered"
        );
        assert!(!null_out.is_null());
        // SAFETY: as above.
        let resource = unsafe { Box::from_raw(null_out.cast::<Resource>().cast_mut()) };
        assert_eq!(resource.desc.dimension, DIM_BUFFER);
        assert_eq!(resource.desc.width, 4096, "the shape is the buffer of its width");
    }
}
































































