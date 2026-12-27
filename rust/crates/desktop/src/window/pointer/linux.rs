//! X11 tells which window is under the pointer. Wayland tells each window only about itself.

use gtk::{gdk, prelude::*};
use model::moving::WindowPoint;
use server::Under;
use tao::{platform::unix::WindowExtUnix, window::Window};
use uuid::Uuid;

pub fn window_at_pointer<'a>(windows: impl Iterator<Item = (Uuid, &'a Window)>) -> Under {
    let Some(display) = gdk::Display::default().filter(|display| !display.backend().is_wayland()) else {
        return Under::Unknown;
    };
    let Some(pointer) = display.default_seat().and_then(|seat| seat.pointer()) else { return Under::Unknown };
    let (Some(below), ..) = pointer.window_at_position() else { return Under::Nothing };
    let below = below.toplevel();
    for (id, window) in windows {
        let window = window.gtk_window();
        if window.window().as_ref() != Some(&below) {
            continue;
        }
        let (_, x, y, _) = below.device_position(&pointer);
        // Around the page is the shadow of the window.
        let page = window.child().and_then(|page| page.translate_coordinates(window, 0, 0)).unwrap_or_default();
        return Under::Window(WindowPoint { window: id, x: (x - page.0).into(), y: (y - page.1).into() });
    }
    Under::Nothing
}
