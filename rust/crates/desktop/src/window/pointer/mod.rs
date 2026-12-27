//! Where the pointer is, whichever window has caught it. A tab that is let go outside of its window goes there
//! (Swift: AppCoordinator+TabTransfer.swift).

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
pub use linux::window_at_pointer;
#[cfg(windows)]
pub use windows::window_at_pointer;

use super::memory::Size;
use tao::{dpi::PhysicalPosition, event_loop::EventLoopWindowTarget};

/// Where the first tab of a new window is, from its left edge: beside the open island, or behind the buttons.
const BESIDE_ISLAND: f64 = 320.0;
const BEHIND_BUTTONS: f64 = 230.0;
/// The same from its upper edge.
const DOWN: f64 = 28.0;
/// What the system's own bars take from the lower edge of a screen, more or less.
const BARS: f64 = 60.0;

/// Where a new window of this size has its first tab under the pointer. Wayland does not tell where the pointer is,
/// and chooses the place itself.
pub fn place_for<T>(size: Size, has_island: bool, target: &EventLoopWindowTarget<T>) -> Option<PhysicalPosition<f64>> {
    let at = target.cursor_position().ok()?;
    let screens = target.available_monitors().map(|screen| {
        let (corner, size, scale) = (screen.position(), screen.size(), screen.scale_factor());
        (Area { x: corner.x.into(), y: corner.y.into(), width: size.width.into(), height: size.height.into() }, scale)
    });
    let (screen, scale) = screens.into_iter().find(|(screen, _)| screen.holds(at.x, at.y))?;
    let first_tab = if has_island { BESIDE_ISLAND } else { BEHIND_BUTTONS };
    let window = Area {
        x: at.x - first_tab * scale,
        y: at.y - DOWN * scale,
        width: size.width * scale,
        height: size.height * scale,
    };
    let (x, y) = window.within(Area { height: screen.height - BARS * scale, ..screen });
    Some(PhysicalPosition::new(x, y))
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Area {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl Area {
    fn holds(self, x: f64, y: f64) -> bool {
        (self.x..self.x + self.width).contains(&x) && (self.y..self.y + self.height).contains(&y)
    }

    /// Where it has to be to lie inside of the screen. The upper left corner counts if it is too large.
    fn within(self, screen: Self) -> (f64, f64) {
        let fit = |at: f64, length: f64, from: f64, room: f64| at.min(from + room - length).max(from);
        (fit(self.x, self.width, screen.x, screen.width), fit(self.y, self.height, screen.y, screen.height))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_window_stays_on_the_screen_of_the_pointer() {
        let screen = Area { x: 1920.0, y: 0.0, width: 1280.0, height: 800.0 };
        let place = |x, y| Area { x, y, width: 900.0, height: 600.0 }.within(screen);
        assert_eq!(place(2000.0, 100.0), (2000.0, 100.0));
        assert_eq!(place(1800.0, -20.0), (1920.0, 0.0));
        assert_eq!(place(3100.0, 700.0), (2300.0, 200.0));
        let large = Area { x: 2500.0, y: 300.0, width: 2000.0, height: 1000.0 };
        assert_eq!(large.within(screen), (1920.0, 0.0));
        assert!(screen.holds(1920.0, 799.0) && !screen.holds(1919.0, 10.0) && !screen.holds(2000.0, 800.0));
    }
}
