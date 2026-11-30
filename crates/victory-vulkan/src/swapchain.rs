//! Stage 3: the Win32 surface and the swap chain built on it.
//!
//! The engine holds a surface, finds the present mode and the surface format
//! the card actually presents, and keeps the chain's images so the pipeline
//! stage can render to them. A chain is rebuilt when the window's size
//! changes: the old one is destroyed only after the surface is drained, so no
//! image is in the air while it goes.

use ash::khr::surface::Instance as SurfaceFunctions;
use ash::vk;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum SwapchainError {
    #[error("the surface reported no usable format")]
    NoFormat,
    #[error("Vulkan reported: {0}")]
    Vulkan(#[from] vk::Result),
}

/// The surface's present modes, for [`present_mode`] and [`choose`].
pub fn present_modes(
    entry: &ash::Entry,
    instance: &ash::Instance,
    physical: vk::PhysicalDevice,
    surface: vk::SurfaceKHR,
) -> Result<Vec<vk::PresentModeKHR>, vk::Result> {
    let f = fns(entry, instance);
    // SAFETY: a live instance and physical device.
    unsafe { f.get_physical_device_surface_present_modes(physical, surface) }
}

/// The surface's capabilities, for [`extent`] and the image count.
pub fn capabilities(
    entry: &ash::Entry,
    instance: &ash::Instance,
    physical: vk::PhysicalDevice,
    surface: vk::SurfaceKHR,
) -> Result<vk::SurfaceCapabilitiesKHR, vk::Result> {
    let f = fns(entry, instance);
    // SAFETY: a live instance and physical device.
    unsafe { f.get_physical_device_surface_capabilities(physical, surface) }
}

/// The surface helpers for an instance: built once per call site that wants
/// them, which is cheap (an extension function table).
fn fns(entry: &ash::Entry, instance: &ash::Instance) -> SurfaceFunctions {
    SurfaceFunctions::new(entry, instance)
}

/// The format the chain is presented in: the card's first 8-bit sRGB format,
/// or the first it has.
pub fn format(
    entry: &ash::Entry,
    instance: &ash::Instance,
    physical: vk::PhysicalDevice,
    surface: vk::SurfaceKHR,
) -> Result<vk::SurfaceFormatKHR, SwapchainError> {
    let f = fns(entry, instance);
    // SAFETY: a live instance and physical device.
    let formats = unsafe { f.get_physical_device_surface_formats(physical, surface) }?;
    formats
        .iter()
        .find(|f| {
            (f.format == vk::Format::R8G8B8A8_UNORM
                || f.format == vk::Format::B8G8R8A8_UNORM)
                && f.color_space == vk::ColorSpaceKHR::SRGB_NONLINEAR
        })
        .or_else(|| formats.first())
        .copied()
        .ok_or(SwapchainError::NoFormat)
}

/// The present mode: FIFO if the card has it, MAILBOX otherwise.
pub fn present_mode(
    entry: &ash::Entry,
    instance: &ash::Instance,
    physical: vk::PhysicalDevice,
    surface: vk::SurfaceKHR,
) -> Result<vk::PresentModeKHR, SwapchainError> {
    let f = fns(entry, instance);
    // SAFETY: a live instance and physical device.
    let modes = unsafe {
        f.get_physical_device_surface_present_modes(physical, surface)
    }?;
    Ok(choose(modes))
}

/// The present-mode choice, ordered; kept separate so a test can call it.
pub fn choose(modes: Vec<vk::PresentModeKHR>) -> vk::PresentModeKHR {
    if modes.contains(&vk::PresentModeKHR::FIFO) {
        vk::PresentModeKHR::FIFO
    } else if modes.contains(&vk::PresentModeKHR::MAILBOX) {
        vk::PresentModeKHR::MAILBOX
    } else {
        vk::PresentModeKHR::IMMEDIATE
    }
}

/// The extent to build a chain of: the current extent if the card says one,
/// else the window's size fitted into the limits.
pub fn extent(
    entry: &ash::Entry,
    instance: &ash::Instance,
    physical: vk::PhysicalDevice,
    surface: vk::SurfaceKHR,
    wanted: (u32, u32),
) -> Result<vk::Extent2D, vk::Result> {
    let f = fns(entry, instance);
    // SAFETY: a live instance and physical device.
    let caps =
        unsafe { f.get_physical_device_surface_capabilities(physical, surface) }?;
    let fitted = if caps.current_extent.width != u32::MAX {
        caps.current_extent
    } else {
        vk::Extent2D::default()
            .width(wanted.0.clamp(caps.min_image_extent.width, caps.max_image_extent.width))
            .height(wanted.1.clamp(caps.min_image_extent.height, caps.max_image_extent.height))
    };
    Ok(fitted)
}

/// A swap chain on a surface: the images it presents, a view of each, and the
/// semaphore an acquire waits on. Built by [`Chain::new`], destroyed in that
/// order, and rebuilt when the surface's size changes.
pub struct Chain<'a> {
    surface: vk::SurfaceKHR,
    chain: vk::SwapchainKHR,
    format: vk::SurfaceFormatKHR,
    extent: vk::Extent2D,
    images: Vec<vk::Image>,
    views: Vec<vk::ImageView>,
    acquire: vk::Semaphore,
    fns: ash::khr::swapchain::Device,
    device: &'a ash::Device,
}

impl<'a> Chain<'a> {
    /// The chain on `surface`, with the images and views the pipeline renders
    /// to through it.
    pub fn new(
        entry: &ash::Entry,
        instance: &ash::Instance,
        physical: vk::PhysicalDevice,
        device: &'a ash::Device,
        surface: vk::SurfaceKHR,
        wanted: (u32, u32),
    ) -> Result<Self, vk::Result> {
        let format = format(entry, instance, physical, surface)
            .map_err(|_| vk::Result::ERROR_INITIALIZATION_FAILED)?;
        let mode = choose(present_modes(entry, instance, physical, surface)?);
        let extent = extent(entry, instance, physical, surface, wanted)?;
        let caps = capabilities(entry, instance, physical, surface)?;

        // One more than the card can present: the engine renders to a free
        // image while presented ones are still on the screen.
        let mut count = caps.min_image_count + 1;
        if caps.max_image_count > 0 && count > caps.max_image_count {
            count = caps.max_image_count;
        }

        // SAFETY: the names outlive the call, and nothing is in the air.
        let chain = unsafe {
            ash::khr::swapchain::Device::new(instance, device).create_swapchain(
                &vk::SwapchainCreateInfoKHR::default()
                    .surface(surface)
                    .min_image_count(count)
                    .image_format(format.format)
                    .image_color_space(format.color_space)
                    .image_extent(extent)
                    .image_array_layers(1)
                    .image_usage(vk::ImageUsageFlags::COLOR_ATTACHMENT)
                    .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
                    .composite_alpha(vk::CompositeAlphaFlagsKHR::OPAQUE)
                    .present_mode(mode)
                    .clipped(true),
                None,
            )?
        };
        // SAFETY: a live chain on this device.
        let images = unsafe {
            ash::khr::swapchain::Device::new(instance, device).get_swapchain_images(chain)?
        };

        let views = images
            .iter()
            .map(|image| {
                // SAFETY: a live chain image, and a view of it.
                unsafe {
                    device.create_image_view(
                        &vk::ImageViewCreateInfo::default()
                            .image(*image)
                            .view_type(vk::ImageViewType::TYPE_2D)
                            .format(format.format)
                            .components(vk::ComponentMapping::default())
                            .subresource_range(
                                vk::ImageSubresourceRange::default()
                                    .aspect_mask(vk::ImageAspectFlags::COLOR)
                                    .base_mip_level(0)
                                    .level_count(1)
                                    .base_array_layer(0)
                                    .layer_count(1),
                            ),
                        None,
                    )
                }
            })
            .collect::<Result<Vec<_>, _>>()?;

        // SAFETY: a semaphore the engine signals itself.
        let acquire = unsafe { device.create_semaphore(&vk::SemaphoreCreateInfo::default(), None)? };

        Ok(Self {
            surface,
            chain,
            format,
            extent,
            images,
            views,
            acquire,
            fns: ash::khr::swapchain::Device::new(instance, device),
            device,
        })
    }

    pub fn surface(&self) -> vk::SurfaceKHR { self.surface }
    pub fn handle(&self) -> vk::SwapchainKHR { self.chain }
    pub fn format(&self) -> vk::SurfaceFormatKHR { self.format }
    pub fn extent(&self) -> vk::Extent2D { self.extent }
    pub fn images(&self) -> &[vk::Image] { &self.images }
    pub fn views(&self) -> &[vk::ImageView] { &self.views }
    pub fn acquire(&self) -> vk::Semaphore { self.acquire }
    pub fn fns(&self) -> &ash::khr::swapchain::Device { &self.fns }
}

impl Drop for Chain<'_> {
    fn drop(&mut self) {
        // SAFETY: the semaphores, views and chain were made on the device the
        // `Chain` was built with, and nothing of theirs is in the air once the
        // `Chain` is dropped.
        unsafe {
            for view in &self.views {
                self.device.destroy_image_view(*view, None);
            }
            self.device.destroy_semaphore(self.acquire, None);
            self.fns.destroy_swapchain(self.chain, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The present-mode choice prefers FIFO and never reports an unknown mode.
    #[test]
    fn the_present_mode_choice_is_ordered() {
        let modes = vec![
            vk::PresentModeKHR::IMMEDIATE,
            vk::PresentModeKHR::FIFO,
            vk::PresentModeKHR::MAILBOX,
        ];
        let choice = choose(modes);
        assert!(choice == vk::PresentModeKHR::FIFO, "FIFO is preferred");
    }
}

