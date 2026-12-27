//! Windows tells which window is under the pointer.

use model::moving::WindowPoint;
use server::Under;
use tao::{platform::windows::WindowExtWindows, window::Window};
use uuid::Uuid;
use windows::Win32::{
    Foundation::{HWND, POINT},
    Graphics::Gdi::ScreenToClient,
    UI::WindowsAndMessaging::{GA_ROOT, GetAncestor, GetCursorPos, WindowFromPoint},
};

pub fn window_at_pointer<'a>(windows: impl Iterator<Item = (Uuid, &'a Window)>) -> Under {
    let mut at = POINT::default();
    // SAFETY: These only read what the system knows, and write to the point above.
    let below = unsafe {
        if GetCursorPos(&mut at).is_err() {
            return Under::Unknown;
        }
        GetAncestor(WindowFromPoint(at), GA_ROOT)
    };
    for (id, window) in windows {
        let handle = HWND(window.hwnd() as _);
        if handle != below {
            continue;
        }
        // SAFETY: The window is open, as it is borrowed.
        if !unsafe { ScreenToClient(handle, &mut at) }.as_bool() {
            return Under::Unknown;
        }
        let scale = window.scale_factor();
        return Under::Window(WindowPoint { window: id, x: f64::from(at.x) / scale, y: f64::from(at.y) / scale });
    }
    Under::Nothing
}
