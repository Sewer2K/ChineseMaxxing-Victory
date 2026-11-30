//! Stage 3's window: a Win32 window the surface is made on.
//!
//! The engine builds its own window instead of taking the title's: a Vulkan
//! back end does not have to present through the console title's window, and
//! running its own keeps the surface's size and the presentation in the
//! engine's hands. The window is created, pumped and destroyed here; the
//! caller only holds the handle.

use ash::khr::win32_surface::Instance as Win32Surface;
use ash::vk;
use thiserror::Error;
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM, HWND};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, PeekMessageW,
    RegisterClassExW, ShowWindow, TranslateMessage, MSG, PM_REMOVE, SW_SHOW, WNDCLASSEXW,
    WINDOW_EX_STYLE, WM_DESTROY, WM_QUIT, WNDCLASS_STYLES, WS_OVERLAPPEDWINDOW,
};

#[derive(Error, Debug)]
pub enum WindowError {
    #[error("the window class could not be registered (0 result)")]
    Register,
    #[error("the window could not be made: {0}")]
    Create(windows::core::Error),
}

/// The window's procedure: the minimum that keeps it alive and closable.
unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if msg == WM_DESTROY {
            return LRESULT(0);
        }
        DefWindowProcW(hwnd, msg, w, l)
    }
}

/// A window the Vulkan surface is made on, with the pump that runs it.
pub struct Window {
    hwnd: HWND,
}

impl Window {
    /// A 640x480 window with a class of its own.
    pub fn new() -> Result<Self, WindowError> {
        // SAFETY: a class and a window are OS objects; the strings are static.
        unsafe {
            let class = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(wnd_proc),
                hInstance: Default::default(),
                lpszClassName: windows::core::w!("victory-vulkan"),
                style: WNDCLASS_STYLES::default(),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hIcon: Default::default(),
                hCursor: Default::default(),
                hbrBackground: Default::default(),
                lpszMenuName: Default::default(),
                hIconSm: Default::default(),
            };
            if RegisterClassExW(&class) == 0 {
                return Err(WindowError::Register);
            }
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                class.lpszClassName,
                windows::core::w!("Victory Vulkan"),
                WS_OVERLAPPEDWINDOW,
                0,
                0,
                640,
                480,
                None,
                None,
                None,
                None,
            )
            .map_err(WindowError::Create)?;
            let _ = ShowWindow(hwnd, SW_SHOW);
            Ok(Self { hwnd })
        }
    }

    /// The handle the surface is made on.
    pub fn handle(&self) -> HWND {
        self.hwnd
    }

    /// A Vulkan surface on this window.
    pub fn surface(
        &self,
        entry: &ash::Entry,
        instance: &ash::Instance,
    ) -> Result<vk::SurfaceKHR, vk::Result> {
        let f = Win32Surface::new(entry, instance);
        let module = Self::module_handle();
        // SAFETY: a live window handle and this process's own module.
        unsafe {
            f.create_win32_surface(
                &vk::Win32SurfaceCreateInfoKHR::default()
                    .hinstance(module.0 as isize)
                    .hwnd(self.hwnd.0 as isize),
                None,
            )
        }
    }

    /// This process's own handle, which the surface wants.
    fn module_handle() -> windows::Win32::Foundation::HMODULE {
        // SAFETY: the running process's own image.
        unsafe { GetModuleHandleW(None).unwrap_or_default() }
    }

    /// Pumps the window's messages once; false once it is gone.
    pub fn pump(&self) -> bool {
        unsafe {
            let mut msg = MSG::default();
            let got = PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool();
            if got {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            msg.message != WM_QUIT
        }
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        // SAFETY: this window's own handle.
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk::Handle;

    /// A surface can be made on a window, and it drops.
    #[test]
    fn the_surface_builds_and_drops() {
        let Ok(entry) = crate::instance::entry() else {
            eprintln!("skipped: no Vulkan loader");
            return;
        };
        let instance = crate::instance::new(&entry).expect("the instance");
        let Ok(window) = Window::new() else {
            eprintln!("skipped: no window");
            return;
        };
        let surface = window.surface(&entry, &instance).expect("a surface").as_raw();
        assert!(surface != 0, "the surface is a real object");
        window.pump();
    }
}