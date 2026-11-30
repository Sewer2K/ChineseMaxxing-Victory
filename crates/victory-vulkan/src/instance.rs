//! Stage 1: the Vulkan instance.
//!
//! The engine wants Vulkan 1.2 with the surface and surface-format-2
//! extensions. No layers are enabled: on Windows the NVIDIA driver ships the
//! loader, and validation would cost frame time in a measured run.

use ash::vk;
use std::ffi::CStr;

/// The API version the engine asks for: 1.2, so that the pipeline can use
/// descriptor indexing without a version check.
pub const API: u32 = vk::make_api_version(0, 1, 2, 0);

/// The entry point: the loader, without any crash on a machine that has none.
pub fn entry() -> Result<ash::Entry, ash::LoadingError> {
    unsafe { ash::Entry::load() }
}

/// The layers that are turned on: none. Validation is a build-time choice for
/// the whole engine, not a run-time one.
pub fn layers() -> Vec<&'static CStr> {
    Vec::new()
}

/// The instance extensions: the window presentation ones, plus nothing the
/// engine does not use yet.
pub fn extensions() -> Vec<&'static CStr> {
    vec![
        ash::khr::surface::NAME,
        ash::khr::win32_surface::NAME,
        // Surface capabilities with the newer structure; the swapchain stage
        // reads them when it builds its chain.
        ash::khr::get_surface_capabilities2::NAME,
    ]
}

/// The instance, built with the extensions [`extensions`] names and no layers.
pub fn new(entry: &ash::Entry) -> Result<ash::Instance, vk::Result> {
    let app_info = vk::ApplicationInfo::default()
        .application_name(c"victory")
        .application_version(vk::make_api_version(0, 0, 1, 0))
        .engine_name(c"victory-vulkan")
        .engine_version(vk::make_api_version(0, 0, 1, 0))
        .api_version(API);
    let layers = cstrings(layers());
    let extensions = cstrings(extensions());
    let create = vk::InstanceCreateInfo::default()
        .application_info(&app_info)
        .enabled_layer_names(&layers)
        .enabled_extension_names(&extensions);
    // SAFETY: the names outlive the call, and nothing is in the air.
    unsafe { entry.create_instance(&create, None) }
}

fn cstrings<'a>(names: Vec<&'a CStr>) -> Vec<*const i8> {
    names.into_iter().map(|n| n.as_ptr()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The instance builds on a machine with a Vulkan loader.
    #[test]
    fn the_instance_builds() {
        let Ok(entry) = entry() else {
            eprintln!("skipped: no Vulkan loader");
            return;
        };
        let instance = new(&entry).expect("the instance");
        // SAFETY: the instance is valid until it is destroyed below.
        unsafe {
            let handles = instance.enumerate_physical_devices();
            assert!(handles.is_ok(), "physical devices are listed");
        }
    }
}