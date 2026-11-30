//! Stage 4 stand-in: the pipeline objects the engine reuses.
//!
//! The layer replays a title's command lists, so a pipeline is built once per
//! translated state signature and keyed by it, and the dynamic state the
//! pipeline does not own (viewport, scissor, blend constants, cull mode) is
//! set at draw time rather than in the PSO.

use ash::vk;

/// The dynamic state this engine sets outside the PSO, ordered as the fixed
/// function stages run.
pub const DYNAMIC_STATE: [vk::DynamicState; 4] = [
    vk::DynamicState::VIEWPORT,
    vk::DynamicState::SCISSOR,
    vk::DynamicState::CULL_MODE,
    vk::DynamicState::BLEND_CONSTANTS,
];

/// Vertex input: none for the engine's own path (the layer feeds the card
/// from buffers it fills itself), or a full description for the title's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VertexInput {
    /// The layer's own primitive types: positions from a buffer.
    Engine,
    /// The title's, replayed as the console drew them.
    Title,
}

/// What a translation of one of the title's pipeline state objects becomes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Topology {
    TriangleList,
    TriangleStrip,
    LineList,
    Points,
}

/// What a translation of one of the title's pipeline state objects becomes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signature {
    pub vertex: VertexInput,
    pub topology: Topology,
    pub blend: bool,
}

impl Default for Signature {
    fn default() -> Self {
        Self {
            vertex: VertexInput::Engine,
            topology: Topology::TriangleList,
            blend: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The default signature is a blended triangle list.
    #[test]
    fn the_default_signature_is_a_blended_triangle_list() {
        let s = Signature::default();
        assert_eq!(s.topology, Topology::TriangleList);
        assert!(s.blend);
        assert!(matches!(s.vertex, VertexInput::Engine));
    }
}
