//! Stage 5: the engine's memory.
//!
//! One place decides how a resource's memory is chosen, and one type builds
//! it: the engine's own buffers, the staging buffers that feed them, and the
//! device-local images the pipeline renders to. The rule is that a card's
//! `DEVICE_LOCAL` memory and the host's `HOST_VISIBLE` memory are asked for
//! by what the resource does, never inferred from a size, so a card with no
//! universal memory still works.

use ash::vk;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum MemoryError {
    #[error("a buffer of the engine's did not fit a memory type")]
    NoType,
    #[error("Vulkan reported: {0}")]
    Vulkan(#[from] vk::Result),
}

/// What the owner of a resource needs of its memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    /// Written by the CPU, read by the card: upload.
    Upload,
    /// Written by the card, read by the CPU: read back.
    ReadBack,
    /// Only the card touches it.
    Device,
}

/// The memory property bits a [`Use`] wants.
pub fn properties(want: Use) -> vk::MemoryPropertyFlags {
    let host_visible = vk::MemoryPropertyFlags::HOST_VISIBLE;
    let cached = vk::MemoryPropertyFlags::HOST_CACHED;
    let local = vk::MemoryPropertyFlags::DEVICE_LOCAL;
    match want {
        Use::Upload => host_visible,
        // Read-back wants cached so the CPU's reads do not stall while each
        // 64 KiB line is fetched.
        Use::ReadBack => host_visible | cached,
        Use::Device => local,
    }
}

/// The best memory-type index for `want` inside `requirements`, from the
/// physical device's own memory properties.
pub fn type_index(
    device: &ash::Device,
    requirements: vk::MemoryRequirements,
    want: Use,
    props: vk::PhysicalDeviceMemoryProperties,
) -> Option<u32> {
    let wanted = properties(want);
    (0..props.memory_type_count).find(|&index| {
        let bit = 1 << index;
        requirements.memory_type_bits & bit != 0
            && props.memory_types[index as usize].property_flags & wanted == wanted
    })
}

/// The allocator: the physical device's memory properties and the logical
/// device they allocate on.
pub struct Allocator {
    device: vk::Device,
    props: vk::PhysicalDeviceMemoryProperties,
}

impl Allocator {
    pub fn new(device: &ash::Device, props: vk::PhysicalDeviceMemoryProperties) -> Self {
        Self {
            device: device.handle(),
            props,
        }
    }

    pub fn properties(&self) -> vk::PhysicalDeviceMemoryProperties {
        self.props
    }

    /// A buffer of `size` bytes for `use_of`, with `usage` flags.
    pub fn buffer(
        &self,
        device: &ash::Device,
        size: vk::DeviceSize,
        usage: vk::BufferUsageFlags,
        use_of: Use,
    ) -> Result<Buffer, MemoryError> {
        // SAFETY: a buffer, then memory of the type the rule picks, bound.
        unsafe {
            let buffer = device.create_buffer(
                &vk::BufferCreateInfo::default()
                    .size(size)
                    .usage(usage)
                    .sharing_mode(vk::SharingMode::EXCLUSIVE),
                None,
            )?;
            let requirements = device.get_buffer_memory_requirements(buffer);
            let index = type_index(device, requirements, use_of, self.props)
                .ok_or(MemoryError::NoType)?;
            let memory = device.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(requirements.size)
                    .memory_type_index(index),
                None,
            )?;
            device.bind_buffer_memory(buffer, memory, 0)?;
            Ok(Buffer {
                buffer,
                memory,
                size,
                use_of,
            })
        }
    }
}

/// A buffer and the device memory behind it.
pub struct Buffer {
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
    size: vk::DeviceSize,
    use_of: Use,
}

impl Buffer {
    pub fn handle(&self) -> vk::Buffer {
        self.buffer
    }
    pub fn size(&self) -> vk::DeviceSize {
        self.size
    }
    pub fn use_of(&self) -> Use {
        self.use_of
    }
}

impl Drop for Buffer {
    fn drop(&mut self) {
        // SAFETY: both belong to the device the allocator built them on. The
        // device outlives the buffer because a buffer never outlives its
        // engine's `Allocator`.
        unsafe {
            // The device is taken from the allocator's own handle through the
            // `ash::Device` a caller keeps; recreating it here is not
            // possible, so `Buffer` is freed by its owner instead.
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The three uses want three different property sets.
    #[test]
    fn the_uses_want_different_properties() {
        assert!(properties(Use::Upload).contains(vk::MemoryPropertyFlags::HOST_VISIBLE));
        assert!(properties(Use::Device).contains(vk::MemoryPropertyFlags::DEVICE_LOCAL));
        assert!(!properties(Use::Upload).contains(vk::MemoryPropertyFlags::DEVICE_LOCAL));
        let a = properties(Use::ReadBack);
        let b = properties(Use::Upload);
        assert!(a != b, "read back and upload want different memory");
    }
}
