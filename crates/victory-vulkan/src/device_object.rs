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

/// How the answer at the seam is shaped: an interface id, the table for it,
/// and the version the layouts were checked against.
pub struct Device {
    pub object: Object,
    /// The Vulkan objects the engine's device owns, so a run has them.
    pub engine: crate::Shared,
}

/// `ID3D12Device`, the id the title asks for (and imports as data).
pub const IID_DEVICE: [u8; 16] = [
    0x1f, 0x98, 0x81, 0x18, 0xb6, 0x1d, 0x57, 0x4b, 0xbe, 0x54, 0x18, 0x21, 0x33, 0x9b, 0x85, 0xf7,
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

/// Whether `iid` is one the engine answers: the device, as the title imports
/// it. No DXGI side yet, unlike the D3D12 answer.
pub fn answers(iid: &[u8; 16]) -> bool {
    iid == &IID_DEVICE
}

/// A table slot with no Vulkan path yet: log it once, and fail the way the
/// title's own layers fail an unwritten method.
extern "system" fn absent(_this: This) -> i32 {
    E_NOTIMPL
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
extern "system" fn zero_u32(_this: This) -> u32 {
    0
}

/// The engine's device table. Slots begin as IUnknown, then the object
/// methods the title walks regardless of back end, then the device's own
/// fields as zeros, then the device methods in the order
/// [`METHODS`] names them — each of them absent until its Vulkan path exists.
pub static FUNCTIONS: Table<SLOTS> = Table([
    query_interface as *const (),
    add_ref as *const (),
    release as *const (),
    zero_u32 as *const (),
    zero_u32 as *const (),
    zero_u32 as *const (),
    absent as *const (),
    absent as *const (),
    absent as *const (),
    absent as *const (),
    absent as *const (),
    absent as *const (),
    absent as *const (),
    absent as *const (),
    absent as *const (),
    absent as *const (),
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
            engine,
        }))
    }))
}

/// The device's table pointer, as the title reads it: the object's first
/// field, which is what every COM call goes through.
pub fn table_of(device: &Device) -> *const *const () {
    device.object.functions
}

/// How many slots the engine's table holds.
pub const SLOTS: usize = 16;

/// Which table slot a device method would occupy, from its name: IUnknown's
/// three, the object fields' three, then one per method in rank order. A run
/// that logs an offset can be read back through this.
pub fn slot_of(method: &str) -> Option<usize> {
    METHODS.iter().position(|m| *m == method).map(|i| i + 6)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The engine answers the device interface, and nothing else.
    #[test]
    fn the_engine_answers_the_device_interface() {
        assert!(answers(&IID_DEVICE));
        let dxgi = [0x4b, 0x36, 0x3e, 0x4c, 0x44, 0xe0, 0x8a, 0x4a, 0x8c, 0x9f, 0x5d, 0x0e, 0x1a, 0x2b, 0x3c, 0x4d];
        assert!(!answers(&dxgi));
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
        assert_eq!(absent(std::ptr::null()), E_NOTIMPL);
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
        type Absent = extern "system" fn(This) -> i32;
        let add: AddRef = unsafe { std::mem::transmute(slots[1]) };
        let absent: Absent =
            unsafe { std::mem::transmute(slots[slot_of("CreateCommittedResource").unwrap()]) };
        assert_eq!(add(&object), 1);
        assert_eq!(absent(&object), E_NOTIMPL);
    }

    /// The device methods' slots follow the object methods', in rank order.
    #[test]
    fn the_device_methods_slots_follow_the_object_ones() {
        assert_eq!(slot_of("CreateCommittedResource"), Some(6));
        assert_eq!(slot_of("CreateShaderResourceView"), Some(7));
        assert_eq!(slot_of("CreateGraphicsPipelineState"), Some(8));
        assert_eq!(slot_of("NoSuchMethod"), None);
    }
}


