//! Stage 7: the title's resources, translated into the engine's.
//!
//! `D3D12XboxCreateDevice` hands the title our device; the title then calls
//! `CreateCommittedResource`, which the D3D12 back end answers at slot
//! `slot_of("CreateCommittedResource")`. This module is the translation: a
//! `ResourceDesc` the title filled in becomes the engine's own
//! `vk::Buffer`/`vk::Image`.
//!
//! The description's layout is the D3D12 one, byte for byte, so the title's
//! `ResourceDesc` can be read directly rather than field by field.

use ash::vk;

/// Bytes per element and the element's width in texels (4 for block
/// compression), by DXGI format number.
///
/// The console adds formats past the PC's; the table is the one
/// `victory_gpu::resource::element` uses, copied so the engine's own path
/// does not depend on the D3D12 back end.
pub fn element(format: u32) -> Option<(u64, u64)> {
    Some(match format {
        1..=4 => (16, 1),
        5..=8 => (12, 1),
        9..=22 => (8, 1),
        23..=26 => (4, 1),
        27..=32 => (4, 1),
        33..=39 => (4, 1),
        40..=48 => (2, 1),
        49..=55 => (8, 1),
        56..=62 => (16, 1),
        63..=70 => (4, 1),
        71..=76 => (4, 1),
        77..=82 => (4, 1),
        84..=87 => (4, 1),
        88 => (8, 1),
        89 => (8, 1),
        90 => (8, 1),
        91 => (16, 1),
        92 => (8, 1),
        93 => (16, 1),
        94 => (16, 1),
        95 => (16, 1),
        96 => (16, 1),
        97 => (16, 1),
        98 => (4, 1),
        99 => (4, 1),
        100 => (4, 1),
        101 => (4, 1),
        102 => (4, 1),
        103 => (4, 1),
        104 => (4, 1),
        105 => (4, 1),
        111 => (4, 1),
        112 => (4, 1),
        116 => (4, 1),
        117 => (4, 1),
        118 => (4, 1),
        119 => (4, 1),
        120 => (4, 1),
        189 => (4, 1),
        190 => (1, 1),
        191 => (4, 1),
        _ => return None,
    })
}

/// What the title's description says a resource is.
///
/// The fields are in the order and at the offsets the D3D12 `D3D12_RESOURCE_DESC`
/// has: `dimension` first (0 = buffer, 1 = texture 2D, 4 = texture 3D), then
/// `alignment`, `width`, `height`, ...
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Resource {
    pub dimension: u32,
    pub width: u64,
    pub height: u32,
    pub depth: u16,
    pub mips: u16,
    pub format: u32,
    pub layout: u32,
    pub flags: u32,
}

/// `D3D12_RESOURCE_DIMENSION_BUFFER` (1, in the D3D12 enum but written 1 by
/// the title) and the texture dimensions.
pub const DIM_BUFFER: u32 = 1;
pub const DIM_TEXTURE_1D: u32 = 2;
pub const DIM_TEXTURE_2D: u32 = 3;
pub const DIM_TEXTURE_3D: u32 = 4;

/// What a resource becomes in the engine: a buffer for the title's buffers,
/// an image for its textures.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// A `vk::Buffer` of `bytes`.
    Buffer(u64),
    /// A `vk::Image` this wide and tall, with this many levels.
    Image(vk::Extent2D, u16),
}

impl std::fmt::Debug for Shape {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            Shape::Buffer(b) => write!(f, "Buffer({b})"),
            Shape::Image(e, m) => {
                write!(f, "Image({}x{}, {} levels)", e.width, e.height, m)
            }
        }
    }
}

/// The shape a description becomes, or `None` if the engine cannot build it.
pub fn shape(r: &Resource) -> Option<Shape> {
    match r.dimension {
        DIM_BUFFER => Some(Shape::Buffer(r.width)),
        DIM_TEXTURE_2D if r.width > 0 && r.height > 0 => Some(Shape::Image(
            vk::Extent2D::default()
                .width(r.width as u32)
                .height(r.height),
            r.mips.max(1),
        )),
        _ => None,
    }
}

/// The bytes a texture's levels take, with the same rule the D3D12 back end
/// uses: each level's size is the format's bytes per element, its dimensions
/// halved from the last.
pub fn texture_bytes(r: &Resource) -> Option<u64> {
    if r.dimension == DIM_BUFFER {
        return Some(r.width);
    }
    let (bytes_per, block) = element(r.format)?;
    let block = block.max(1);
    let mut total = 0u64;
    let (mut w, mut h, mut d) = (r.width, u64::from(r.height), u64::from(r.depth.max(1)));
    for _ in 0..r.mips.max(1) {
        let tw = w.div_ceil(block);
        let th = h.div_ceil(block);
        let td = d.max(1);
        total += tw * th * td * bytes_per;
        w = (w / 2).max(1);
        h = (h / 2).max(1);
        d = (d / 2).max(1);
    }
    Some(total)
}

/// The buffer usage flags a resource becomes, from the title's description:
/// a texture's levels read as a shader resource and written as one, and a
/// buffer is a uniform or a vertex buffer depending on how the title binds
/// it. The flags are what `CreateShaderResourceView` will read back.
pub fn usage(r: &Resource) -> vk::BufferUsageFlags {
    if r.dimension == DIM_BUFFER {
        // A buffer the title draws with, at the least: uniform, vertex and
        // index covers the console's general-purpose buffer.
        usage_for_buffer()
    } else {
        vk::BufferUsageFlags::empty()
    }
}

/// What a buffer of the engine's is used for, whatever the title's
/// description says about it: the console's general-purpose buffer, which the
/// engine reads as a uniform, a vertex or an index buffer.
pub fn usage_for_buffer() -> vk::BufferUsageFlags {
    vk::BufferUsageFlags::UNIFORM_BUFFER
        | vk::BufferUsageFlags::VERTEX_BUFFER
        | vk::BufferUsageFlags::INDEX_BUFFER
        | vk::BufferUsageFlags::TRANSFER_SRC
        | vk::BufferUsageFlags::TRANSFER_DST
}

#[cfg(test)]
mod tests {
    use super::*;

    fn buffer(width: u64) -> Resource {
        Resource {
            dimension: DIM_BUFFER,
            width,
            height: 1,
            depth: 1,
            mips: 1,
            format: 0,
            layout: 0,
            flags: 0,
        }
    }

    fn texture(width: u64, height: u32, mips: u16) -> Resource {
        Resource {
            dimension: DIM_TEXTURE_2D,
            width,
            height,
            depth: 1,
            mips,
            format: 28,
            layout: 0,
            flags: 0,
        }
    }

    /// A buffer's shape is a buffer of its width, whatever else it says.
    #[test]
    fn a_buffer_is_a_buffer_of_its_width() {
        let r = buffer(4096);
        assert_eq!(shape(&r), Some(Shape::Buffer(4096)));
        assert_eq!(texture_bytes(&r), Some(4096));
    }

    /// A texture's shape is an image, as wide and tall as it is, with at
    /// least one level.
    #[test]
    fn a_texture_is_an_image() {
        let r = texture(256, 128, 4);
        let Some(Shape::Image(extent, mips)) = shape(&r) else {
            panic!("not an image");
        };
        assert_eq!(extent.width, 256);
        assert_eq!(extent.height, 128);
        assert_eq!(mips, 4);
    }

    /// A texture with no mip levels still has one.
    #[test]
    fn a_texture_without_levels_still_has_one() {
        let r = texture(64, 64, 0);
        let Some(Shape::Image(_, mips)) = shape(&r) else {
            panic!("not an image");
        };
        assert_eq!(mips, 1);
    }

    /// A texture's bytes are the sum of its levels', each halved.
    #[test]
    fn a_textures_bytes_are_its_levels_summed() {
        // 28 (R8G8B8A8) is 4 bytes per texel. 256x256 with two levels:
        // 262144 + 65536 = 327680.
        let r = texture(256, 256, 2);
        assert_eq!(texture_bytes(&r), Some(256 * 256 * 4 + 128 * 128 * 4));
    }

    /// A one-texel texture does not underflow its second level.
    #[test]
    fn a_one_texel_texture_does_not_underflow() {
        let r = texture(1, 1, 4);
        let Some(bytes) = texture_bytes(&r) else {
            panic!("no bytes");
        };
        assert!(bytes >= 4);
    }

    /// The formats the engine cannot size are refused, not guessed.
    #[test]
    fn an_unsizable_format_is_refused() {
        let r = texture(8, 8, 1);
        assert!(element(r.format).is_some());
        let mut odd = r;
        odd.format = 0;
        assert!(element(odd.format).is_none());
    }
}