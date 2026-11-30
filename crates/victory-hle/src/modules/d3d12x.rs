//! `d3d12_xs.dll`: virtual memory setup, device creation, root signature
//! serialization. The device and everything it creates live in
//! `victory-gpu`.

use std::ffi::c_void;

use victory_gpu::device;
use victory_gpu::object::{HRESULT, Iid, Object};
/// The answers' failure codes, the same ones the D3D12 back end returns.
const E_INVALIDARG: HRESULT = 0x8007_0057_u32 as i32;
const E_NOINTERFACE: HRESULT = 0x8000_4002_u32 as i32;
const E_FAIL: HRESULT = 0x8000_4005_u32 as i32;
/// What the engine's answer returns for success, named as the D3D12 one is.
const E_OK: HRESULT = 0;

use crate::{HleExport, HleModule};

/// Device creation; first hands the device the title's general allocator
/// (`XMemAlloc`, which honours the title's hooks) for resource memory.
///
/// The back end is chosen once, by `VICTORY_BACKEND=vulkan`. The D3D12 back
/// end is the default and answers exactly as it always has; the engine's
/// object answers only the device interface, and its device methods are
/// unwritten, so a run under `=vulkan` logs the first method the title asks
/// for and stops. That is the measurement, not a regression.
extern "system" fn create_device(
    adapter: *const c_void,
    parameters: *const u32,
    iid: *const Iid,
    out: *mut *const Object,
) -> HRESULT {
    // Both back ends need the title's allocator, whoever answers: the title's
    // resource memory is its own, either way.
    victory_gpu::resource::use_allocator(super::xmem::XMemAlloc, super::xmem::XMemFree);
    victory_gpu::resource::use_page_mapper(super::xmem::map_alias);
    victory_gpu::resource::use_many_page_mapper(super::xmem::map_aliases);
    #[cfg(windows)]
    victory_gpu::on_failure(host_gpu_failed);

    match victory_vulkan::handoff::backend() {
        victory_vulkan::handoff::Backend::D3D12 => device::create(adapter, parameters, iid, out),
        victory_vulkan::handoff::Backend::Vulkan => {
            create_with_engine(adapter, parameters, iid, out)
        }
    }
}

/// The engine's answer: a device the title can hold, on the interface it
/// asked for, and nothing else yet.
#[cfg(windows)]
fn create_with_engine(
    _adapter: *const c_void,
    parameters: *const u32,
    iid: *const Iid,
    out: *mut *const Object,
) -> HRESULT {
    if parameters.is_null() || iid.is_null() || out.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: checked non-null; the title passes its parameters and an id.
    let (version, iid) = unsafe { (parameters.read(), &*iid) };
    tracing::info!(
        version = format_args!("{version:#x}"),
        "D3D12.X device, engine back end"
    );
    if !victory_vulkan::device_object::answers(&iid) {
        tracing::warn!(
            iid = %victory_gpu::object::guid_text(&iid),
            "the engine answers the device interface only"
        );
        return E_NOINTERFACE;
    }
    // The engine, built once: a run that creates a device has a Vulkan loader.
    let Ok(engine) = victory_vulkan::Engine::new() else {
        tracing::warn!("no Vulkan engine: the device is D3D12 instead");
        return device::create(_adapter, parameters, iid, out);
    };
    let engine = std::sync::Arc::new(engine);
    let device = match victory_vulkan::device_object::device(engine) {
        Ok(device) => device,
        Err(_) => return E_FAIL,
    };
    // The title reads the object's first field as its table. The engine's
    // object header is laid out exactly as the D3D12 one is, so this is the
    // same pointer arithmetic, not a conversion.
    // SAFETY: the object is static and outlives the title.
    unsafe { *out = (&raw const device.object).cast::<Object>() };
    E_OK
}

/// A host GPU failure ends the run like a crash: reported to the crash log,
/// then the process ends as the console ends a title.
#[cfg(windows)]
fn host_gpu_failed(what: &str) -> ! {
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};
    victory_loader::log_crash(&format!("VIctory: host GPU failure: {what}"));
    const DXGI_ERROR_DEVICE_REMOVED: u32 = 0x887A_0005;
    // SAFETY: ends our own process.
    unsafe { TerminateProcess(GetCurrentProcess(), DXGI_ERROR_DEVICE_REMOVED) };
    unreachable!("the process has ended")
}

/// Translates `container` into the cache ([`use_shader_cache`]) ahead of
/// any run: whether it was there already, or why it does not translate.
pub fn precompile(container: &[u8]) -> Result<bool, String> {
    #[cfg(windows)]
    {
        victory_gpu::shader_cache::precompile(container)
    }
    #[cfg(not(windows))]
    {
        let _ = container;
        Err("no host".into())
    }
}

/// The fork's offline warm-up (`victory translate --warm`), by
/// [`precompile`]: whether it was translated now.
pub fn warm_shader(container: &[u8]) -> Result<bool, String> {
    #[cfg(windows)]
    {
        victory_gpu::shader_cache::precompile(container).map(|was_there| !was_there)
    }
    #[cfg(not(windows))]
    {
        let _ = container;
        Err("no shader cache on this host".into())
    }
}

/// Keeps the host's translations of the title's shaders in `dir` (a
/// folder of the cache) across runs, and its compiled pipelines beside it
/// (`pipelines`).
pub fn use_shader_cache(dir: std::path::PathBuf) {
    #[cfg(windows)]
    {
        victory_gpu::pipeline::use_pipeline_cache(dir.with_file_name("pipelines"));
        victory_gpu::shader_cache::use_shader_cache(dir);
    }
    #[cfg(not(windows))]
    let _ = dir;
}

pub(crate) fn module() -> HleModule {
    HleModule {
        name: "d3d12x",
        dlls: &["d3d12_xs.dll"],
        exports: vec![
            HleExport {
                name: "D3D12ConfigureVirtualMemoryX",
                address: device::configure_virtual_memory as *const () as usize,
            },
            HleExport {
                name: "D3D12XboxCreateDevice",
                address: create_device as *const () as usize,
            },
            HleExport {
                name: "D3D12SerializeRootSignature",
                address: victory_gpu::root::serialize as *const () as usize,
            },
            HleExport {
                name: "D3D12SerializeVersionedRootSignature",
                address: victory_gpu::root::serialize_versioned as *const () as usize,
            },
            // The AMD upscaler's (Series S).
            HleExport {
                name: "D3D12CreateRootSignatureDeserializer",
                address: victory_gpu::root::create_deserializer as *const () as usize,
            },
            // A data import: the title reads the id at this address.
            HleExport {
                name: "IID_ID3D12Device",
                address: (&raw const device::IID) as usize,
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{HleResolver, HostPolicy};
    use victory_loader::ImportResolver;
    use victory_loader::Resolution;
    use victory_pe::ImportSymbol;

    #[test]
    fn the_interface_id_import_is_bound_to_data() {
        let symbol = ImportSymbol::Name {
            hint: 0,
            name: "IID_ID3D12Device".into(),
        };
        let r = HleResolver::new(HostPolicy::none());
        let Resolution::Found { address, .. } = r.resolve("d3d12_xs.dll", &symbol) else {
            panic!("not bound");
        };
        // SAFETY: the address is our static id.
        assert_eq!(unsafe { *(address as *const [u8; 16]) }, device::IID);
    }
}
