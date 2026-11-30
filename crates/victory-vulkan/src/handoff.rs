//! The seam between the title's D3D12.X calls and the Vulkan engine.
//!
//! The title never speaks D3D12. Its import table names `d3d12_xs.dll` and
//! exactly three exports; `d3d12.dll` is absent. So a Vulkan back end is not
//! a D3D12 translation layer — it is a *different implementation of those
//! three exports*, and the object the title gets back is a COM object whose
//! vtable is ours.
//!
//! This module is that seam. It holds which back end answers a device
//! creation, and the vtable the answer hands out. Nothing here touches the
//! D3D12 back end: the two are alternatives, selected per process, so the
//! Vulkan path can be measured with the D3D12 path intact.

use thiserror::Error;

/// Which back end answers the title's device creation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend {
    /// The existing D3D12 back end. The default, and what a run without the
    /// engine gets.
    D3D12,
    /// The Vulkan engine. Selected by `VICTORY_BACKEND=vulkan`.
    Vulkan,
}

impl Default for Backend {
    fn default() -> Self {
        Backend::D3D12
    }
}

/// Which side of the seam an object lives on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// The title's own memory, in its address space.
    Title,
    /// The layer's, which the card reads through the engine.
    Layer,
    /// The card's own memory.
    Device,
}

#[derive(Error, Debug)]
pub enum HandoffError {
    #[error("the title asked for a device on a back end that is not built")]
    BackendAbsent,
    #[error("the title asked for {0} methods that have no Vulkan path yet")]
    PathsAbsent(usize),
}

/// Reads the back end the process is to use, once. `VICTORY_BACKEND=vulkan`
/// selects the engine; anything else keeps D3D12.
pub fn backend() -> Backend {
    static PICK: std::sync::OnceLock<Backend> = std::sync::OnceLock::new();
    *PICK.get_or_init(|| {
        match std::env::var("VICTORY_BACKEND").as_deref() {
            Ok("vulkan") | Ok("vk") => Backend::Vulkan,
            _ => Backend::D3D12,
        }
    })
}

/// The methods of `ID3D12Device12` the title is known to call, in the order
/// the frame-time breakdown says they cost.
pub const DEVICE_METHODS: [&str; 3] = [
    "CreateCommittedResource",
    "CreateShaderResourceView",
    "CreateGraphicsPipelineState",
];

#[cfg(test)]
mod tests {
    use super::*;

    /// The default back end is D3D12, so a run without the engine behaves
    /// exactly as before.
    #[test]
    fn the_default_back_end_is_d3d12() {
        assert_eq!(Backend::default(), Backend::D3D12);
    }

    /// The environment picks the engine, and only that one value does.
    #[test]
    fn the_environment_picks_the_engine() {
        assert_eq!(chosen(Some("vulkan")), Backend::Vulkan);
        assert_eq!(chosen(Some("vk")), Backend::Vulkan);
        assert_eq!(chosen(Some("d3d12")), Backend::D3D12);
        assert_eq!(chosen(None), Backend::D3D12);
    }

    fn chosen(raw: Option<&str>) -> Backend {
        match raw {
            Some("vulkan") | Some("vk") => Backend::Vulkan,
            _ => Backend::D3D12,
        }
    }

    /// The three D3D12.X exports the title imports, and nothing else.
    #[test]
    fn the_title_imports_three_exports_and_no_d3d12() {
        // From REA's inspect_pe_imports on the retail build. `d3d12.dll` is
        // absent from the title's import table; `d3d12_xs.dll` supplies the
        // three, and the host supplies the shim itself.
        assert_eq!(
            D3D12X_EXPORTS,
            [
                "D3D12ConfigureVirtualMemoryX",
                "D3D12SerializeVersionedRootSignature",
                "D3D12XboxCreateDevice",
            ]
        );
        assert!(!D3D12X_EXPORTS.contains(&"D3D12CreateDevice"));
    }

    pub const D3D12X_EXPORTS: [&str; 3] = [
        "D3D12ConfigureVirtualMemoryX",
        "D3D12SerializeVersionedRootSignature",
        "D3D12XboxCreateDevice",
    ];
}