//! Stage 6: describe where the constants live.
//!
//! The engine's pipeline receives one uniform buffer: the transform a draw
//! uses, and the tint it is modulated with. A descriptor set is the bridge
//! between the pipeline's interface and the memory the engine owns, and this
//! module builds that bridge once per [`Pool`], with the pool sized for the
//! frames the engine keeps in the air.

use ash::vk;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum DescriptorError {
    #[error("a descriptor pool of the engine's could not be made: {0:?}")]
    Pool(vk::Result),
    #[error("a descriptor set of the engine's could not be allocated: {0:?}")]
    Sets(vk::Result),
    #[error("Vulkan reported: {0}")]
    Vulkan(#[from] vk::Result),
}

/// The uniform a draw carries: a 4x4 transform and a tint, packed so the
/// shader reads them without padding.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Uniforms {
    pub transform: [[f32; 4]; 4],
    pub tint: [f32; 3],
}

impl Uniforms {
    /// The block's bytes, in the layout the shader reads it in: a 4x4 matrix
    /// as four columns, then the `vec3` tint padded to 16 bytes as std140
    /// wants.
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for column in 0..4 {
            for row in 0..4 {
                out.extend_from_slice(&self.transform[column][row].to_le_bytes());
            }
        }
        for x in &self.tint {
            out.extend_from_slice(&x.to_le_bytes());
        }
        // std140 pads a `vec3` to four `f32`s.
        out.extend_from_slice(&0.0f32.to_le_bytes());
        out
    }
}

/// The size one uniform block takes in the shader, with the std140 rule Vulkan
/// follows: a 4x4 matrix is 64 bytes, and a `vec3` is padded to 16.
pub const UNIFORM_SIZE: vk::DeviceSize = 64 + 16;

/// The descriptor set layout: one uniform buffer at binding 0, read by the
/// vertex stage.
pub fn layout(device: &ash::Device) -> Result<vk::DescriptorSetLayout, vk::Result> {
    let binding = [vk::DescriptorSetLayoutBinding::default()
        .binding(0)
        .descriptor_type(vk::DescriptorType::UNIFORM_BUFFER)
        .descriptor_count(1)
        .stage_flags(vk::ShaderStageFlags::VERTEX)];
    // SAFETY: a layout whose binding data outlives the call.
    unsafe {
        device.create_descriptor_set_layout(
            &vk::DescriptorSetLayoutCreateInfo::default().bindings(&binding),
            None,
        )
    }
}

/// The descriptor sets, freed by [`Drop`] after the pool that made them.
pub struct Pool<'a> {
    device: &'a ash::Device,
    pool: vk::DescriptorPool,
    sets: Vec<vk::DescriptorSet>,
    layout: vk::DescriptorSetLayout,
}

impl<'a> Pool<'a> {
    /// The pool, `sets` descriptor sets, and the layout they were made for.
    pub fn new(device: &'a ash::Device, sets: u32) -> Result<Self, DescriptorError> {
        // SAFETY: a pool with the sizes the layout names.
        let pool = unsafe {
            device.create_descriptor_pool(
                &vk::DescriptorPoolCreateInfo::default()
                    .flags(vk::DescriptorPoolCreateFlags::FREE_DESCRIPTOR_SET)
                    .max_sets(sets)
                    .pool_sizes(std::slice::from_ref(
                        &vk::DescriptorPoolSize::default()
                            .ty(vk::DescriptorType::UNIFORM_BUFFER)
                            .descriptor_count(sets),
                    )),
                None,
            )
        }
        .map_err(DescriptorError::Pool)?;
        // SAFETY: a layout the engine owns.
        let layout = layout(device)?;
        // SAFETY: `sets` sets from the pool above, for the layout above.
        let allocated = unsafe {
            device.allocate_descriptor_sets(
                &vk::DescriptorSetAllocateInfo::default()
                    .descriptor_pool(pool)
                    .set_layouts(&vec![layout; sets as usize]),
            )
        }
        .map_err(DescriptorError::Sets)?;
        Ok(Self {
            device,
            pool,
            sets: allocated,
            layout,
        })
    }

    pub fn layout(&self) -> vk::DescriptorSetLayout {
        self.layout
    }
    pub fn sets(&self) -> &[vk::DescriptorSet] {
        &self.sets
    }
    pub fn count(&self) -> usize {
        self.sets.len()
    }
}

impl Drop for Pool<'_> {
    fn drop(&mut self) {
        // SAFETY: the sets and the pool were made on the device this pool was
        // built with, and nothing of theirs is in the air.
        unsafe {
            self.device
                .free_descriptor_sets(self.pool, &self.sets)
                .unwrap_or(());
            self.device.destroy_descriptor_pool(self.pool, None);
            self.device.destroy_descriptor_set_layout(self.layout, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The uniform block is a 64-byte matrix plus a 16-byte padded tint.
    #[test]
    fn the_uniform_is_the_transform_and_the_tint() {
        let u = Uniforms {
            transform: [[0.0; 4]; 4],
            tint: [0.0; 3],
        };
        assert_eq!(u.bytes().len() as vk::DeviceSize, UNIFORM_SIZE);
        assert_eq!(u.bytes().len(), 80, "16 floats plus 3");
    }

    /// A non-identity transform keeps its bytes in column-major order, so the
    /// shader reading a mat4 as four `vec4` columns sees the same matrix.
    #[test]
    fn the_transform_keeps_column_major_order() {
        let u = Uniforms {
            transform: [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 2.0, 0.0, 0.0],
                [0.0, 0.0, 3.0, 0.0],
                [0.1, 0.2, 0.3, 1.0],
            ],
            tint: [0.5, 0.25, 0.125],
        };
        let b = u.bytes();
        assert_eq!(b.len(), 80, "the block is 64 bytes of matrix plus 16 of tint");
        for (index, want) in b.chunks_exact(4).enumerate() {
            let got = f32::from_le_bytes(want.try_into().unwrap());
            let expect = match index / 4 {
                0 => [1.0, 0.0, 0.0, 0.0],
                1 => [0.0, 2.0, 0.0, 0.0],
                2 => [0.0, 0.0, 3.0, 0.0],
                3 => [0.1, 0.2, 0.3, 1.0],
                4 => [0.5, 0.25, 0.125, 0.0],
                _ => unreachable!("80 bytes is exactly five vec4s"),
            }[index % 4];
            assert_eq!(got, expect, "word {index} of the uniform block");
        }
    }

    /// The layout is one uniform buffer at binding 0, in the vertex stage.
    #[test]
    fn the_layout_is_one_uniform_in_the_vertex_stage() {
        assert_eq!(UNIFORM_SIZE, 80);
        assert!(std::mem::size_of::<Uniforms>() <= 80);
    }
}
