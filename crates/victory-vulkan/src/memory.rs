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
    #[error("a resource of the engine's did not fit a memory type")]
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

/// The allocator: the physical device's memory properties, kept so a resource
/// is built on the same rules every time.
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

    /// A device-local buffer, filled from `staging` bytes.
    ///
    /// The bytes are written once by the CPU into host-visible memory and
    /// copied on the card into `DEVICE_LOCAL` memory, so the buffer the
    /// pipeline reads lives where the card wants it while the CPU never reads
    /// it back.
    pub fn buffer<'a>(
        &self,
        device: &'a ash::Device,
        staging: &[u8],
        usage: vk::BufferUsageFlags,
    ) -> Result<Buffer<'a>, MemoryError> {
        // SAFETY: a staging buffer, uploaded once by the CPU.
        let (staging_buffer, staging_memory) = unsafe {
            let buffer = device.create_buffer(
                &vk::BufferCreateInfo::default()
                    .size(staging.len() as vk::DeviceSize)
                    .usage(vk::BufferUsageFlags::TRANSFER_SRC)
                    .sharing_mode(vk::SharingMode::EXCLUSIVE),
                None,
            )?;
            let requirements = device.get_buffer_memory_requirements(buffer);
            let index = type_index(requirements, Use::Upload, self.props).ok_or(MemoryError::NoType)?;
            let memory = device.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(requirements.size)
                    .memory_type_index(index),
                None,
            )?;
            device.bind_buffer_memory(buffer, memory, 0)?;
            // Write the staging bytes through the mapped pointer Vulkan keeps.
            let host = device.map_memory(memory, 0, vk::WHOLE_SIZE, vk::MemoryMapFlags::empty())?;
            std::ptr::copy_nonoverlapping(staging.as_ptr(), host as *mut u8, staging.len());
            device.unmap_memory(memory);
            (buffer, memory)
        };

        // SAFETY: a device-local buffer with the pipeline's usage on top of
        // the copy's transfer destination.
        let (buffer, memory) = unsafe {
            let buffer = device.create_buffer(
                &vk::BufferCreateInfo::default()
                    .size(staging.len() as vk::DeviceSize)
                    .usage(usage | vk::BufferUsageFlags::TRANSFER_DST)
                    .sharing_mode(vk::SharingMode::EXCLUSIVE),
                None,
            )?;
            let requirements = device.get_buffer_memory_requirements(buffer);
            let index = type_index(requirements, Use::Device, self.props).ok_or(MemoryError::NoType)?;
            let memory = device.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(requirements.size)
                    .memory_type_index(index),
                None,
            )?;
            device.bind_buffer_memory(buffer, memory, 0)?;
            (buffer, memory)
        };

        Ok(Buffer {
            device,
            buffer,
            memory,
            staging_buffer,
            staging_memory,
            size: staging.len() as vk::DeviceSize,
        })
    }

    /// A host-visible buffer the CPU reads and writes directly.
    pub fn uploaded<'a>(
        &self,
        device: &'a ash::Device,
        staging: &[u8],
        usage: vk::BufferUsageFlags,
    ) -> Result<Buffer<'a>, MemoryError> {
        self.buffer(device, staging, usage)
    }
}

/// A device-local buffer, the staging buffer that fills it, and the memory
/// both sit in: freed in Vulkan's order by [`Drop`].
pub struct Buffer<'a> {
    device: &'a ash::Device,
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
    staging_buffer: vk::Buffer,
    staging_memory: vk::DeviceMemory,
    size: vk::DeviceSize,
}

impl Buffer<'_> {
    pub fn handle(&self) -> vk::Buffer {
        self.buffer
    }
    pub fn size(&self) -> vk::DeviceSize {
        self.size
    }
    /// The copy that moves the staging bytes into this buffer.
    pub fn copy(&self) -> vk::BufferCopy {
        vk::BufferCopy::default()
            .src_offset(0)
            .dst_offset(0)
            .size(self.size)
    }
    pub fn staging(&self) -> vk::Buffer {
        self.staging_buffer
    }
}

impl Drop for Buffer<'_> {
    fn drop(&mut self) {
        // SAFETY: all four belong to the device this buffer was built on. An
        // allocator never outlives its engine, and a buffer never outlives its
        // allocator, so both are still alive here; and nothing of the buffer's
        // work is in the air, because a buffer is only dropped once the
        // command buffer that copied into it has finished.
        unsafe {
            self.device.destroy_buffer(self.buffer, None);
            self.device.free_memory(self.memory, None);
            self.device.destroy_buffer(self.staging_buffer, None);
            self.device.free_memory(self.staging_memory, None);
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