//! Stage 4: the pipeline and the frame it renders.
//!
//! The engine's own shaders are WGSL, compiled to SPIR-V with `naga` when the
//! engine starts. The pipeline uses dynamic rendering, so no render-pass
//! objects exist: a command list begins a dynamic rendering block, binds the
//! pipeline, and draws. That suits the layer, which replays a title's command
//! lists rather than owning a scene graph.
//!
//! A frame is: acquire an image from the chain, record one command buffer
//! that clears it, submit with the acquire semaphore, present with a
//! render-complete semaphore, and wait for the queue to go idle.

use ash::vk;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum RenderError {
    #[error("a shader of the engine's did not translate: {0}")]
    Shader(String),
    #[error("Vulkan reported: {0}")]
    Vulkan(#[from] vk::Result),
}

/// The engine's vertex stage: a triangle from `gl_VertexIndex`, with no vertex
/// buffers, so the engine's own geometry needs no vertex allocation at all.
pub const VERTEX: &str = r#"
struct Output {
    @builtin(position) position: vec4<f32>,
}

// The triangle's three corners in clip space, chosen by `gl_VertexIndex`.
var<private> CORNERS: array<vec2<f32>, 3> = array<vec2<f32>, 3>(
    vec2<f32>(0.0, 0.5),
    vec2<f32>(-0.45, -0.4),
    vec2<f32>(0.45, -0.4),
);

@vertex
fn main(@builtin(vertex_index) index: u32) -> Output {
    var out: Output;
    let xy = CORNERS[index % 3u];
    out.position = vec4<f32>(xy.x, xy.y, 0.0, 1.0);
    return out;
}
"#;

/// The engine's vertex stage for a quad from a vertex buffer: one vertex per
/// point, with its color, so the geometry comes from memory the engine owns
/// rather than from `gl_VertexIndex`.
pub const QUAD_VERTEX: &str = r#"
struct Vertex {
    @location(0) position: vec2<f32>,
    @location(1) color: vec3<f32>,
}

struct Output {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec3<f32>,
}

@vertex
fn main(in: Vertex) -> Output {
    var out: Output;
    out.position = vec4<f32>(in.position, 0.0, 1.0);
    out.color = in.color;
    return out;
}
"#;

/// The engine's fragment stage for the same quad, interpolating the color
/// the vertex buffer carries so the picture proves the buffer was read.
pub const QUAD_FRAGMENT: &str = r#"
@fragment
fn main(@location(0) color: vec3<f32>) -> @location(0) vec4<f32> {
    return vec4<f32>(color, 1.0);
}
"#;
/// The engine's fragment stage: one flat color, so the output is a known
/// picture rather than a picture that depends on the scene.
pub const FRAGMENT: &str = r#"
@fragment
fn main() -> @location(0) vec4<f32> {
    return vec4<f32>(0.12, 0.34, 0.62, 1.0);
}
"#;

/// The SPIR-V for a WGSL stage, translated by `naga`.
pub fn spirv(stage: naga::ShaderStage, source: &str) -> Result<Vec<u32>, RenderError> {
    let module = naga::front::wgsl::parse_str(source)
        .map_err(|e| RenderError::Shader(e.to_string()))?;
    let pipeline = naga::back::spv::PipelineOptions {
        shader_stage: stage,
        entry_point: "main".into(),
    };
    let options = naga::back::spv::Options {
        lang_version: (1, 2),
        flags: naga::back::spv::WriterFlags::ADJUST_COORDINATE_SPACE,
        ..Default::default()
    };
    let module_info = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .map_err(|e| RenderError::Shader(e.to_string()))?;
    let options = naga::back::spv::Options {
        lang_version: (1, 2),
        flags: naga::back::spv::WriterFlags::ADJUST_COORDINATE_SPACE,
        ..Default::default()
    };
    let words = naga::back::spv::write_vec(&module, &module_info, &options, Some(&pipeline))
        .map_err(|e| RenderError::Shader(format!("{e:?}")))?;
    Ok(words)
}

/// What one rendered frame needs: the pipeline it draws with, the command
/// pool its command buffers come from, and the semaphore the present waits
/// on. Built by [`Frame::new`] and dropped in Vulkan's order.
pub struct Frame<'a> {
    device: &'a ash::Device,
    vertex: vk::ShaderModule,
    fragment: vk::ShaderModule,
    pipeline: vk::Pipeline,
    layout: vk::PipelineLayout,
    pool: vk::CommandPool,
    buffers: Vec<vk::CommandBuffer>,
    rendered: vk::Semaphore,
    format: vk::Format,
}

impl<'a> Frame<'a> {
    /// The frame machinery for a chain's format and size, on the engine's own
    /// index-only triangle stages.
    pub fn new(
        device: &'a ash::Device,
        queue_family: crate::QueueFamily,
        format: vk::SurfaceFormatKHR,
        extent: vk::Extent2D,
        count: usize,
    ) -> Result<Self, RenderError> {
        // One vertex of the engine's own shape: a position and a colour.
        let binding = [vk::VertexInputBindingDescription::default()
            .binding(0)
            .stride(5 * 4)
            .input_rate(vk::VertexInputRate::VERTEX)];
        let attributes = [
            vk::VertexInputAttributeDescription::default()
                .binding(0)
                .location(0)
                .format(vk::Format::R32G32_SFLOAT)
                .offset(0),
            vk::VertexInputAttributeDescription::default()
                .binding(0)
                .location(1)
                .format(vk::Format::R32G32B32_SFLOAT)
                .offset(8),
        ];
        Self::with_shaders(
            device,
            queue_family,
            format,
            extent,
            count,
            (QUAD_VERTEX, QUAD_FRAGMENT),
            Some((&binding, &attributes)),
        )
    }

    /// The frame machinery on named WGSL stages, with an optional vertex
    /// shape for a pipeline that reads its geometry from a buffer rather than
    /// from `gl_VertexIndex`.
    #[allow(clippy::too_many_arguments)]
    pub fn with_shaders(
        device: &'a ash::Device,
        queue_family: crate::QueueFamily,
        format: vk::SurfaceFormatKHR,
        _extent: vk::Extent2D,
        count: usize,
        stages: (&str, &str),
        vertex: Option<(&[vk::VertexInputBindingDescription], &[vk::VertexInputAttributeDescription])>,
    ) -> Result<Self, RenderError> {
        let (vertex_source, fragment_source) = stages;
        // SAFETY: the words come from the engine's own validated textures.
        let vs = unsafe {
            device.create_shader_module(
                &vk::ShaderModuleCreateInfo::default().code(&spirv(
                    naga::ShaderStage::Vertex,
                    vertex_source,
                )?),
                None,
            )?
        };
        // SAFETY: as above.
        let fs = unsafe {
            device.create_shader_module(
                &vk::ShaderModuleCreateInfo::default().code(&spirv(
                    naga::ShaderStage::Fragment,
                    fragment_source,
                )?),
                None,
            )?
        };
        // SAFETY: a push-constant-free layout with no descriptor sets.
        let layout =
            unsafe { device.create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default(), None)? };

        let stage = |module: vk::ShaderModule, stage: vk::ShaderStageFlags| {
            vk::PipelineShaderStageCreateInfo {
                stage,
                module,
                p_name: c"main".as_ptr(),
                ..Default::default()
            }
        };
        let stages = [
            stage(vs, vk::ShaderStageFlags::VERTEX),
            stage(fs, vk::ShaderStageFlags::FRAGMENT),
        ];
        // The fixed-function states, bound so they outlive the call.
        let vertex_input = match vertex {
            Some((bindings, attributes)) => vk::PipelineVertexInputStateCreateInfo::default()
                .vertex_binding_descriptions(bindings)
                .vertex_attribute_descriptions(attributes),
            None => vk::PipelineVertexInputStateCreateInfo::default(),
        };
        let input_assembly = vk::PipelineInputAssemblyStateCreateInfo::default()
            .topology(vk::PrimitiveTopology::TRIANGLE_LIST);
        let viewport =
            vk::PipelineViewportStateCreateInfo::default().scissor_count(1).viewport_count(1);
        let raster = vk::PipelineRasterizationStateCreateInfo::default()
            .polygon_mode(vk::PolygonMode::FILL)
            .cull_mode(vk::CullModeFlags::NONE)
            .line_width(1.0);
        let multisample = vk::PipelineMultisampleStateCreateInfo::default()
            .rasterization_samples(vk::SampleCountFlags::TYPE_1);
        // The attachment's blend, and the state that owns it.
        let attachment = vk::PipelineColorBlendAttachmentState::default()
            .color_write_mask(vk::ColorComponentFlags::RGBA)
            .blend_enable(true)
            .src_color_blend_factor(vk::BlendFactor::SRC_ALPHA)
            .dst_color_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
            .color_blend_op(vk::BlendOp::ADD)
            .src_alpha_blend_factor(vk::BlendFactor::ONE)
            .dst_alpha_blend_factor(vk::BlendFactor::ZERO)
            .alpha_blend_op(vk::BlendOp::ADD);
        let blend = vk::PipelineColorBlendStateCreateInfo::default()
            .logic_op_enable(false)
            .attachments(std::slice::from_ref(&attachment));
        let dynamic =
            vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&DYNAMIC_STATE_LIST);
        let mut rendering = vk::PipelineRenderingCreateInfo::default()
            .color_attachment_formats(std::slice::from_ref(&format.format))
            .depth_attachment_format(vk::Format::UNDEFINED);
        let create = vk::GraphicsPipelineCreateInfo::default()
            .stages(&stages)
            .vertex_input_state(&vertex_input)
            .input_assembly_state(&input_assembly)
            .viewport_state(&viewport)
            .rasterization_state(&raster)
            .multisample_state(&multisample)
            .color_blend_state(&blend)
            .dynamic_state(&dynamic)
            .layout(layout)
            .push_next(&mut rendering);
        // SAFETY: one pipeline, with everything it names alive.
        let pipeline = unsafe {
            device.create_graphics_pipelines(vk::PipelineCache::null(), &[create], None)
        }
        .map_err(|(_, e)| RenderError::Vulkan(e))?
        .into_iter()
        .next()
        .unwrap();

        // SAFETY: a pool for the queue family that submits the frame.
        let pool = unsafe {
            device.create_command_pool(
                &vk::CommandPoolCreateInfo::default()
                    .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER)
                    .queue_family_index(queue_family.index),
                None,
            )?
        };
        // SAFETY: `count` buffers from the pool above.
        let buffers = unsafe {
            device.allocate_command_buffers(
                &vk::CommandBufferAllocateInfo::default()
                    .command_pool(pool)
                    .level(vk::CommandBufferLevel::PRIMARY)
                    .command_buffer_count(count as u32),
            )?
        };
        // SAFETY: a semaphore the present waits on.
        let rendered =
            unsafe { device.create_semaphore(&vk::SemaphoreCreateInfo::default(), None)? };

        Ok(Self {
            device,
            vertex: vs,
            fragment: fs,
            pipeline,
            layout,
            pool,
            buffers,
            rendered,
            format: format.format,
        })
    }

    // Unused legacy
    #[allow(dead_code)]
    fn legacy_new(
        device: &'a ash::Device,
        queue_family: crate::QueueFamily,
        format: vk::SurfaceFormatKHR,
        extent: vk::Extent2D,
        count: usize,
    ) -> Result<Self, RenderError> {
        // SAFETY: the words come from the engine's own validated textures.
        let vs = unsafe {
            device.create_shader_module(
                &vk::ShaderModuleCreateInfo::default().code(&spirv(
                    naga::ShaderStage::Vertex,
                    VERTEX,
                )?),
                None,
            )?
        };
        // SAFETY: as above.
        let fs = unsafe {
            device.create_shader_module(
                &vk::ShaderModuleCreateInfo::default().code(&spirv(
                    naga::ShaderStage::Fragment,
                    FRAGMENT,
                )?),
                None,
            )?
        };
        // SAFETY: a push-constant-free layout with no descriptor sets.
        let layout =
            unsafe { device.create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default(), None)? };

        let stage = |module: vk::ShaderModule, stage: vk::ShaderStageFlags| vk::PipelineShaderStageCreateInfo {
            stage,
            module,
            p_name: c"main".as_ptr(),
            ..Default::default()
        };
        let stages = [stage(vs, vk::ShaderStageFlags::VERTEX), stage(fs, vk::ShaderStageFlags::FRAGMENT)];
        // The fixed-function states, bound so they outlive the call.
        let vertex_input = vk::PipelineVertexInputStateCreateInfo::default();
        let input_assembly = vk::PipelineInputAssemblyStateCreateInfo::default()
            .topology(vk::PrimitiveTopology::TRIANGLE_LIST);
        let viewport = vk::PipelineViewportStateCreateInfo::default().scissor_count(1).viewport_count(1);
        let raster = vk::PipelineRasterizationStateCreateInfo::default()
            .polygon_mode(vk::PolygonMode::FILL)
            .cull_mode(vk::CullModeFlags::NONE)
            .line_width(1.0);
        let multisample = vk::PipelineMultisampleStateCreateInfo::default()
            .rasterization_samples(vk::SampleCountFlags::TYPE_1);
        // The attachment's blend, and the state that owns it.
        let attachment = vk::PipelineColorBlendAttachmentState::default()
            .color_write_mask(vk::ColorComponentFlags::RGBA)
            .blend_enable(true)
            .src_color_blend_factor(vk::BlendFactor::SRC_ALPHA)
            .dst_color_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
            .color_blend_op(vk::BlendOp::ADD)
            .src_alpha_blend_factor(vk::BlendFactor::ONE)
            .dst_alpha_blend_factor(vk::BlendFactor::ZERO)
            .alpha_blend_op(vk::BlendOp::ADD);
        let blend = vk::PipelineColorBlendStateCreateInfo::default()
            .logic_op_enable(false)
            .attachments(std::slice::from_ref(&attachment));
        let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&DYNAMIC_STATE_LIST);
        let mut rendering = vk::PipelineRenderingCreateInfo::default()
            .color_attachment_formats(std::slice::from_ref(&format.format))
            .depth_attachment_format(vk::Format::UNDEFINED);
        let create = vk::GraphicsPipelineCreateInfo::default()
            .stages(&stages)
            .vertex_input_state(&vertex_input)
            .input_assembly_state(&input_assembly)
            .viewport_state(&viewport)
            .rasterization_state(&raster)
            .multisample_state(&multisample)
            .color_blend_state(&blend)
            .dynamic_state(&dynamic)
            .layout(layout)
            .push_next(&mut rendering);        // SAFETY: one pipeline, with everything it names alive.
        let pipeline = unsafe { device.create_graphics_pipelines(vk::PipelineCache::null(), &[create], None) }
            .map_err(|(_, e)| RenderError::Vulkan(e))?
            .into_iter()
            .next()
            .unwrap();

        // SAFETY: a pool for the queue family that submits the frame.
        let pool = unsafe {
            device.create_command_pool(
                &vk::CommandPoolCreateInfo::default()
                    .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER)
                    .queue_family_index(queue_family.index),
                None,
            )?
        };
        // SAFETY: `count` buffers from the pool above.
        let buffers = unsafe {
            device.allocate_command_buffers(
                &vk::CommandBufferAllocateInfo::default()
                    .command_pool(pool)
                    .level(vk::CommandBufferLevel::PRIMARY)
                    .command_buffer_count(count as u32),
            )?
        };
        // SAFETY: a semaphore the present waits on.
        let rendered = unsafe { device.create_semaphore(&vk::SemaphoreCreateInfo::default(), None)? };

        Ok(Self {
            device,
            vertex: vs,
            fragment: fs,
            pipeline,
            layout,
            pool,
            buffers,
            rendered,
            format: format.format,
        })
    }

    pub fn pipeline(&self) -> vk::Pipeline {
        self.pipeline
    }
    pub fn buffers(&self) -> &[vk::CommandBuffer] {
        &self.buffers
    }
    pub fn rendered(&self) -> vk::Semaphore {
        self.rendered
    }
    pub fn format(&self) -> vk::Format {
        self.format
    }
}

/// The dynamic state one of the engine's command buffers carries, set at
/// record time rather than in the PSO.
pub const DYNAMIC_STATE_LIST: [vk::DynamicState; 4] = crate::pipeline::DYNAMIC_STATE;

impl Drop for Frame<'_> {
    fn drop(&mut self) {
        // SAFETY: all of this belongs to the device the frame was built with.
        unsafe {
            self.device.destroy_semaphore(self.rendered, None);
            self.device.destroy_command_pool(self.pool, None);
            self.device.destroy_pipeline(self.pipeline, None);
            self.device.destroy_pipeline_layout(self.layout, None);
            self.device.destroy_shader_module(self.vertex, None);
            self.device.destroy_shader_module(self.fragment, None);
        }
    }
}

/// The size of one group of engine command buffers, and how many groups.
pub const COPIES_PER_POOL: u32 = 64;

#[cfg(test)]
mod tests {
    use super::*;

    /// The quad's vertex stage, which reads its input from a buffer, translates.
    #[test]
    fn the_quads_vertex_stage_translates() {
        let words = spirv(naga::ShaderStage::Vertex, QUAD_VERTEX).expect("the quad vertex stage");
        assert_eq!(words[0], 0x0723_0203, "the SPIR-V magic number");
    }

    /// The quad's fragment stage, which carries a color, translates.
    #[test]
    fn the_quads_fragment_stage_translates() {
        let words =
            spirv(naga::ShaderStage::Fragment, QUAD_FRAGMENT).expect("the quad fragment stage");
        assert_eq!(words[0], 0x0723_0203, "the SPIR-V magic number");
    }

    /// The engine's own vertex stage translates to SPIR-V.
    #[test]
    fn the_engines_vertex_stage_translates() {
        let words = spirv(naga::ShaderStage::Vertex, VERTEX).expect("the vertex stage");
        assert_eq!(words[0], 0x0723_0203, "the SPIR-V magic number");
        assert!(words.len() > 8, "it is a real module");
    }

    /// The engine's own fragment stage translates to SPIR-V.
    #[test]
    fn the_engines_fragment_stage_translates() {
        let words = spirv(naga::ShaderStage::Fragment, FRAGMENT).expect("the fragment stage");
        assert_eq!(words[0], 0x0723_0203, "the SPIR-V magic number");
    }
}




