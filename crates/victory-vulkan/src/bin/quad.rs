//! A quad from engine-owned memory, presented by the Vulkan engine.
//!
//! Where `triangle` drew the whole frame with `gl_VertexIndex` and no vertex
//! data, this builds a vertex buffer in the engine's own memory: the CPU
//! writes four coloured vertices into a staging buffer, the card copies them
//! into `DEVICE_LOCAL` memory, and the pipeline reads them back as vertex
//! attributes. The gradient that comes out is the proof the buffer was read.

use ash::vk as avk;
use std::sync::Arc;
use std::time::Duration;
use victory_vulkan as vk;

/// One vertex: a clip-space position and the colour it carries.
#[repr(C)]
#[derive(Clone, Copy)]
struct Vertex {
    position: [f32; 2],
    color: [f32; 3],
}

/// The quad's four corners, each with the colour that proves it was read from
/// the buffer: top-left red, top-right green, bottom-left blue, bottom-right
/// yellow, so a correct render shows four distinct corners.
fn quad() -> Vec<Vertex> {
    let (red, green, blue, yellow) = (
        [1.0, 0.15, 0.2],
        [0.2, 1.0, 0.25],
        [0.2, 0.35, 1.0],
        [1.0, 0.95, 0.2],
    );
    vec![
        Vertex { position: [-0.55, -0.5], color: red },
        Vertex { position: [-0.55, 0.5], color: blue },
        Vertex { position: [0.55, 0.5], color: yellow },
        Vertex { position: [-0.55, -0.5], color: red },
        Vertex { position: [0.55, 0.5], color: yellow },
        Vertex { position: [0.55, -0.5], color: green },
    ]
}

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

    let chain =
        vk::swapchain::Chain::new(&entry, &instance, physical, &device, surface, (640, 480))
            .expect("a swap chain");
    let extent = chain.extent();

    // SAFETY: the physical device's memory properties, read once.
    let props = unsafe {
        instance.get_physical_device_memory_properties(physical)
    };
    let allocator = vk::memory::Allocator::new(&device, props);

    // The quad's geometry, in the engine's own memory.
    let vertices = quad();
    let bytes: Vec<u8> = vertices
        .iter()
        .flat_map(|v| {
            let mut out = Vec::new();
            out.extend_from_slice(&v.position[0].to_le_bytes());
            out.extend_from_slice(&v.position[1].to_le_bytes());
            out.extend_from_slice(&v.color[0].to_le_bytes());
            out.extend_from_slice(&v.color[1].to_le_bytes());
            out.extend_from_slice(&v.color[2].to_le_bytes());
            out
        })
        .collect();

    let buffer = allocator
        .buffer(
            &device,
            &bytes,
            avk::BufferUsageFlags::VERTEX_BUFFER,
        )
        .expect("a vertex buffer in the engine's memory");

    // SAFETY: a command buffer that copies the staging bytes into the buffer.
    let copy = unsafe {
        let cmd = device
            .allocate_command_buffers(
                &avk::CommandBufferAllocateInfo::default()
                    .command_pool(
                        device
                            .create_command_pool(
                                &avk::CommandPoolCreateInfo::default()
                                    .flags(avk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER)
                                    .queue_family_index(family.index),
                                None,
                            )
                            .expect("a pool"),
                    )
                    .level(avk::CommandBufferLevel::PRIMARY)
                    .command_buffer_count(1),
            )
            .expect("one command buffer")[0];
        device
            .begin_command_buffer(
                cmd,
                &avk::CommandBufferBeginInfo::default()
                    .flags(avk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )
            .expect("a recording begins");
        device.cmd_copy_buffer(cmd, buffer.staging(), buffer.handle(), std::slice::from_ref(&buffer.copy()));
        device.end_command_buffer(cmd).expect("a recording ends");
        cmd
    };

    // SAFETY: the copy is submitted and waited for before anything reads the buffer.
    unsafe {
        let queue = device.get_device_queue(family.index, 0);
        device
            .queue_submit(
                queue,
                std::slice::from_ref(
                    &avk::SubmitInfo::default()
                        .command_buffers(std::slice::from_ref(&copy)),
                ),
                avk::Fence::null(),
            )
            .expect("the copy submits");
        device.queue_wait_idle(queue).expect("the copy lands");
    }

    let frame = vk::render::Frame::new(
        &device,
        family,
        chain.format(),
        extent,
        chain.images().len(),
    )
    .expect("the frame machinery");

    println!(
        "Victory Vulkan quad: {} engine-owned bytes, {} x {}",
        buffer.size(),
        extent.width,
        extent.height
    );

    let pool = {
        // SAFETY: a pool for the family that submits the frame.
        unsafe {
            device.create_command_pool(
                &avk::CommandPoolCreateInfo::default()
                    .flags(avk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER)
                    .queue_family_index(family.index),
                None,
            )
            .expect("a pool")
        }
    };

    let mut index = 0u32;
    let deadline = std::time::Instant::now() + Duration::from_secs(4);
    while std::time::Instant::now() < deadline {
        if !window.pump() {
            break;
        }
        // SAFETY: an acquire on the chain's own semaphore.
        let image = unsafe {
            chain
                .fns()
                .acquire_next_image(
                    chain.handle(),
                    u64::MAX,
                    chain.acquire(),
                    avk::Fence::null(),
                )
                .expect("an image")
        }
        .0;
        let cmd = frame.buffers()[index as usize % frame.buffers().len()];
        // SAFETY: resetting and re-recording one of our own command buffers.
        unsafe {
            let _ = device.reset_command_buffer(cmd, avk::CommandBufferResetFlags::empty());
            let _ = device.begin_command_buffer(
                cmd,
                &avk::CommandBufferBeginInfo::default()
                    .flags(avk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            );
            let clear = avk::ClearValue {
                color: avk::ClearColorValue {
                    float32: [0.04, 0.05, 0.09, 1.0],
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
                            .image_view(chain.views()[image as usize])
                            .image_layout(avk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                            .load_op(avk::AttachmentLoadOp::CLEAR)
                            .store_op(avk::AttachmentStoreOp::STORE)
                            .clear_value(clear),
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
            // The quad's geometry, read from the engine's own memory.
            device.cmd_bind_vertex_buffers(cmd, 0, std::slice::from_ref(&buffer.handle()), &[0]);
            device.cmd_draw(cmd, 6, 1, 0, 0);
            device.cmd_end_rendering(cmd);
            let _ = device.end_command_buffer(cmd);
        }
        // SAFETY: the waits and signals match what the chain and frame own.
        unsafe {
            let queue = device.get_device_queue(family.index, 0);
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
                    .image_indices(std::slice::from_ref(&image)),
            );
            let _ = device.queue_wait_idle(queue);
        }
        index += 1;
        std::thread::sleep(Duration::from_millis(16));
    }

    // SAFETY: nothing of the queue's work is in the air.
    unsafe {
        let _ = device.device_wait_idle();
        device.destroy_command_pool(pool, None);
    }
    drop(frame);
    drop(buffer);
    drop(chain);
    drop(window);
    println!("Victory Vulkan quad: done");
}
