//! Stage 2: the physical device and the logical device built on it.
//!
//! The engine picks a discrete card first: on a notebook with iGPU+NPU
//! sharing the display, Vulkan may otherwise take the wrong one. Queues are
//! asked for only what a single submission thread needs.

use ash::vk;
use std::ffi::CStr;

use crate::{Error, QueueFamily};

/// The device extensions to ask for. A missing one is reported, not fatal: the
/// swapchain stage needs the swap chain one, and refuses with a clear error if
/// it is gone.
pub fn device_extensions() -> Vec<&'static CStr> {
    vec![
        ash::khr::swapchain::NAME,
        ash::khr::dynamic_rendering::NAME,
    ]
}

/// Lower is better: discrete before integrated before the rest.
fn rank(instance: &ash::Instance, device: vk::PhysicalDevice) -> u8 {
    // SAFETY: a live physical device.
    let props = unsafe { instance.get_physical_device_properties(device) };
    match props.device_type {
        vk::PhysicalDeviceType::DISCRETE_GPU => 0,
        vk::PhysicalDeviceType::INTEGRATED_GPU => 1,
        _ => 2,
    }
}

/// Whether the device has a graphics queue family, and its index.
pub fn graphics_family(
    instance: &ash::Instance,
    device: vk::PhysicalDevice,
) -> Option<QueueFamily> {
    // SAFETY: a live physical device.
    let families = unsafe { instance.get_physical_device_queue_family_properties(device) };
    families.iter().position(|f| {
        f.queue_count > 0 && f.queue_flags.contains(vk::QueueFlags::GRAPHICS)
    }).map(|index| QueueFamily {
        index: index as u32,
        count: 1,
    })
}

/// Picks a physical device: the best-ranked one with a graphics queue family.
pub fn pick(
    entry: &ash::Entry,
    instance: &ash::Instance,
) -> Result<vk::PhysicalDevice, Error> {
    // SAFETY: a live instance.
    let handles = unsafe { instance.enumerate_physical_devices() }?;
    if handles.is_empty() {
        return Err(Error::NoDevice("no physical device at all".into()));
    }
    let mut best: Option<(vk::PhysicalDevice, u8)> = None;
    for device in &handles {
        if graphics_family(instance, *device).is_none() {
            continue;
        }
        let score = rank(instance, *device);
        if best.is_none_or(|(_, old)| score < old) {
            best = Some((*device, score));
        }
    }
    best.map(|(d, _)| d)
        .ok_or_else(|| Error::NoDevice("no device had a graphics queue".into()))
}

/// The logical device on `physical`, with the queues in `family`.
pub fn logical(
    instance: &ash::Instance,
    physical: vk::PhysicalDevice,
) -> Result<(QueueFamily, ash::Device), Error> {
    let family = graphics_family(instance, physical)
        .ok_or_else(|| Error::NoDevice("no graphics queue family".into()))?;

    let priority = [1.0f32];
    let queue_info = [vk::DeviceQueueCreateInfo::default()
        .queue_family_index(family.index)
        .queue_priorities(&priority)];
    let names: Vec<*const i8> = device_extensions()
        .into_iter()
        .map(|n| n.as_ptr())
        .collect();
    let mut dynamic = vk::PhysicalDeviceDynamicRenderingFeatures {
        dynamic_rendering: vk::TRUE,
        ..Default::default()
    };
    let create = vk::DeviceCreateInfo::default()
        .queue_create_infos(&queue_info)
        .enabled_extension_names(&names)
        .push_next(&mut dynamic);
    // SAFETY: the names outlive the call; the device is created with the queue.
    let device = unsafe { instance.create_device(physical, &create, None) }?;
    Ok((family, device))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A logical device builds from the picked physical device, and holds.
    #[test]
    fn the_device_builds() {
        let Ok(entry) = crate::instance::entry() else {
            eprintln!("skipped: no Vulkan loader");
            return;
        };
        let instance = crate::instance::new(&entry).expect("the instance");
        let physical = pick(&entry, &instance).expect("a physical device");
        let (family, device) = logical(&instance, physical).expect("a logical device");
        assert!(family.count >= 1);
        // SAFETY: the device is valid until it is destroyed below.
        unsafe {
            device.destroy_device(None);
            instance.destroy_instance(None);
        }
    }
}
