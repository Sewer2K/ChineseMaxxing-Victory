//! A windowed triangle, presented by the Vulkan engine under construction.
//!
//! Run it to see the ground-up render path: instance, device, surface,
//! swapchain, pipeline and a frame loop, on a real card.

use ash::vk as avk;
use std::sync::Arc;
use std::time::Duration;
use victory_vulkan as vk;

fn main() {
    let entry = vk::instance::entry().expect("a Vulkan loader");
    let instance = vk::instance::new(&entry).expect("the instance");
    let physical = vk::device::pick(&entry, &instance).expect("a physical device");
    let (family, device) = vk::device::logical(&instance, physical).expect("a logical device");
    let device = Arc::new(device);
    let window = vk::surface::Window::new().expect("a window");
    let surface = window
        .surface(&entry, &instance)
        .expect("a surface on the window");

    let chain = vk::swapchain::Chain::new(
        &entry,
        &instance,
        physical,
        &device,
        surface,
        (640, 480),
    )
    .expect("a swap chain");

    let extent = chain.extent();
    let frame = vk::render::Frame::new(
        &device,
        family,
        chain.format(),
        extent,
        chain.images().len(),
    )
    .expect("the frame machinery");

    let queue =
        unsafe { device.get_device_queue(family.index, 0) };
    let pool = {
        // SAFETY: a pool for the family that submits the frame.
        unsafe {
            device.create_command_pool(
                &avk::CommandPoolCreateInfo::default()
                    .flags(avk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER)
                    .queue_family_index(family.index),
                None,
            )
            .expect("a command pool")
        }
    };

    println!(
        "Victory Vulkan: presenting {}x{}",
        extent.width, extent.height
    );

    let mut frame_index = 0u32;
    let deadline = std::time::Instant::now() + Duration::from_secs(4);
    while std::time::Instant::now() < deadline {
        if !window.pump() {
            break;
        }
        // SAFETY: an acquire on the chain's own semaphore.
        let index = unsafe {
            chain
                .fns()
                .acquire_next_image(
                    chain.handle(),
                    u64::MAX,
                    chain.acquire(),
                    avk::Fence::null(),
                )
                .expect("an image from the chain")
        }
        .0;
        let cmd = frame.buffers()[frame_index as usize % frame.buffers().len()];
        // SAFETY: resetting one of our own command buffers.
        unsafe {
            let _ = device.reset_command_buffer(cmd, avk::CommandBufferResetFlags::empty());
            let _ = device.begin_command_buffer(
                cmd,
                &avk::CommandBufferBeginInfo::default()
                    .flags(avk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            );
            let color = avk::ClearValue {
                color: avk::ClearColorValue {
                    float32: [0.05, 0.09, 0.18, 1.0],
                },
            };
            device.cmd_begin_rendering(
                cmd,
                &avk::RenderingInfo::default()
                    .render_area(avk::Rect2D {
                        offset: avk::Offset2D { x: 0, y: 0 },
                        extent,
                    })
                    .layer_count(1)
                    .color_attachments(std::slice::from_ref(
                        &avk::RenderingAttachmentInfo::default()
                            .image_view(chain.views()[index as usize])
                            .image_layout(avk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                            .load_op(avk::AttachmentLoadOp::CLEAR)
                            .store_op(avk::AttachmentStoreOp::STORE)
                            .clear_value(color),
                    )),
            );
            device.cmd_bind_pipeline(cmd, avk::PipelineBindPoint::GRAPHICS, frame.pipeline());
            device.cmd_set_viewport(
                cmd,
                0,
                std::slice::from_ref(
                    &avk::Viewport::default()
                        .width(extent.width as f32)
                        .height(extent.height as f32)
                        .max_depth(1.0),
                ),
            );
            device.cmd_set_scissor(
                cmd,
                0,
                std::slice::from_ref(&avk::Rect2D {
                    offset: avk::Offset2D { x: 0, y: 0 },
                    extent,
                }),
            );
            device.cmd_draw(cmd, 3, 1, 0, 0);
            device.cmd_end_rendering(cmd);
            let _ = device.end_command_buffer(cmd);
        }
        // SAFETY: the waits and signals match what the chain and frame own.
        unsafe {
            let waits = [chain.acquire()];
            let signals = [frame.rendered()];
            let stages = [avk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT];
            let _ = device.queue_submit(
                queue,
                std::slice::from_ref(
                    &avk::SubmitInfo::default()
                        .wait_semaphores(&waits)
                        .wait_dst_stage_mask(&stages)
                        .command_buffers(std::slice::from_ref(&cmd))
                        .signal_semaphores(&signals),
                ),
                avk::Fence::null(),
            );
            // SAFETY: a present of the chain's own images.
            let _ = chain.fns().queue_present(
                queue,
                &avk::PresentInfoKHR::default()
                    .wait_semaphores(std::slice::from_ref(&frame.rendered()))
                    .swapchains(std::slice::from_ref(&chain.handle()))
                    .image_indices(std::slice::from_ref(&index)),
            );
            let _ = device.queue_wait_idle(queue);
        }
        frame_index += 1;
        std::thread::sleep(Duration::from_millis(16));
    }

    // Drop in Vulkan's order: the pool, the frame, the chain, the surface.
    // SAFETY: nothing of the queue's work is in the air.
    unsafe {
        let _ = device.device_wait_idle();
        device.destroy_command_pool(pool, None);
    }
    drop(frame);
    drop(chain);
    drop(window);
}



