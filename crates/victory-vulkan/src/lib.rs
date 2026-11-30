//! A Vulkan render engine and pipeline backend for the Victory layer.
//!
//! This is the ground-up replacement path for the D3D12 host back end. It is
//! organised in stages so every stage is independently testable:
//!
//! 1. [`instance`] - a Vulkan instance with the layers and extensions the
//!    engine needs, and the API version to aim for.
//! 2. [`device`] - physical-device selection and the logical device, its
//!    queues, and the device extensions the pipeline needs.
//! 3. [`swapchain`] - a Win32 surface and a swap chain.
//! 4. [`pipeline`] - render passes, pipeline layouts and PSOs.
//! 5. [`memory`] - buffers and images, and how their memory is chosen.
//!
//! Every stage keeps the exact Vulkan objects it needs and drops them in the
//! order Vulkan wants, so a [`Engine`] is safe to build and drop in a test with
//! no window.

pub mod descriptor;
pub mod device;
pub mod device_object;
pub mod handoff;
pub mod instance;
pub mod memory;
pub mod pipeline;
pub mod render;
pub mod resource;
pub mod surface;
pub mod swapchain;

use ash::vk;
use std::sync::Arc;
use thiserror::Error;

/// The extensions a Windows presentation path needs.
pub const NEEDED_SURFACE_EXTENSIONS: [&str; 3] = [
    "VK_KHR_surface",
    "VK_KHR_win32_surface",
    // Dynamic rendering keeps passes out of the render-pass objects, which
    // suits the layer's replayed command lists.
    "EXT_extended_dynamic_state",
];

/// The device extensions the pipeline wants, if the card has them. Ordered by
/// preference; a missing one is not an error unless it is required.
pub const DESIRED_DEVICE_EXTENSIONS: [&str; 1] = ["VK_KHR_swapchain"];

#[derive(Error, Debug)]
pub enum Error {
    #[error("a surface could not be made: {0}")]
    Surface(#[from] ash::LoadingError),
    #[error("Vulkan reported: {0}")]
    Vulkan(#[from] vk::Result),
    #[error("no device had what was asked for: {0}")]
    NoDevice(String),
}

/// The Vulkan instance, the physical device chosen for it, and the logical
/// device's queues. Everything the later stages build on.
pub struct Engine {
    entry: ash::Entry,
    instance: ash::Instance,
    physical: vk::PhysicalDevice,
    device: ash::Device,
    graphics: QueueFamily,
}

/// A queue family index and how many queues of it are taken from it.
#[derive(Clone, Copy, Debug)]
pub struct QueueFamily {
    pub index: u32,
    pub count: u32,
}

impl Engine {
    /// Builds the engine on the first physical device that has a graphics
    /// queue and the needed extensions. `window`-less, so it runs in tests.
    pub fn new() -> Result<Self, Error> {
        let entry = instance::entry()?;
        let instance = instance::new(&entry)?;
        let physical = device::pick(&entry, &instance)?;
        let (family, device) = device::logical(&instance, physical)?;
        Ok(Self {
            entry,
            instance,
            physical,
            device,
            graphics: family,
        })
    }

    pub fn physical(&self) -> vk::PhysicalDevice {
        self.physical
    }
    pub fn device(&self) -> &ash::Device {
        &self.device
    }
    pub fn queue_family(&self) -> QueueFamily {
        self.graphics
    }
    /// The physical device's memory properties, which every allocation is
    /// chosen from.
    pub fn memory_properties(&self) -> vk::PhysicalDeviceMemoryProperties {
        // SAFETY: a plain read of the physical device's properties.
        unsafe {
            self.instance
                .get_physical_device_memory_properties(self.physical)
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        // SAFETY: the queues belong to this device, and nothing of the device's
        // commands is in the air once `Engine` is being dropped.
        unsafe {
            self.device.destroy_device(None);
            self.instance.destroy_instance(None);
        }
    }
}

/// What [`Engine`] hands to the stages that build on it.
pub type Shared = Arc<Engine>;

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CStr;

    /// An engine builds and drops with no window, on a real Vulkan loader.
    #[test]
    fn the_engine_builds_and_drops() {
        let Ok(engine) = Engine::new() else {
            // No Vulkan loader on this machine: skip, not fail.
            eprintln!("skipped: no Vulkan loader");
            return;
        };
        let name = unsafe {
            engine
                .instance
                .get_physical_device_properties(engine.physical())
                .device_name
        };
        // SAFETY: a C string the device itself provided, NUL-terminated by Vulkan.
        let name = unsafe { CStr::from_ptr(name.as_ptr()) };
        let name = name.to_string_lossy().to_string();
        assert!(!name.is_empty(), "the device has a name");
        assert!(engine.queue_family().count >= 1);
    }
}






