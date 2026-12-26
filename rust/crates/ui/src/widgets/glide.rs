//! Scrolling that slows down by itself: after a flick on a touchpad, and between two clicks of a mouse wheel. The web
//! view does the same, but not while somebody else scrolls in its place.

use wasm_bindgen::JsValue;
use web_sys::WheelEvent;

type Pair = (f64, f64);

/// How quickly a flick ends, per second. As in GTK.
const FLICK: f64 = 4.0;
/// How quickly the wheel of a mouse arrives.
const CLICK: f64 = 16.0;
/// The speed of the fingers is that of so many milliseconds.
const LATELY: f64 = 100.0;
/// Who has slowed down to this, in pixels per millisecond, wants to stop there.
const SLOW: f64 = 0.15;

/// A movement that began some time ago. Times are in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glide {
    from: Pair,
    way: Pair,
    friction: f64,
    start: f64,
}

impl Glide {
    /// A click of a mouse wheel, which adds to those that are still on their way.
    pub fn click(from: Pair, by: Pair, before: Option<Self>, now: f64) -> Self {
        let left = before.map_or((0.0, 0.0), |before| before.left(now));
        Self { from, way: (left.0 + by.0, left.1 + by.1), friction: CLICK, start: now }
    }

    pub fn place(self, now: f64) -> Pair {
        let left = self.left(now);
        (self.from.0 + self.way.0 - left.0, self.from.1 + self.way.1 - left.1)
    }

    pub fn is_over(self, now: f64) -> bool {
        let left = self.left(now);
        left.0.abs() < 0.5 && left.1.abs() < 0.5
    }

    fn left(self, now: f64) -> Pair {
        let share = (-self.friction * (now - self.start).max(0.0) / 1_000.0).exp();
        (self.way.0 * share, self.way.1 * share)
    }
}

/// What fingers did on a touchpad lately.
#[derive(Clone, Debug, Default)]
pub struct Fingers(Vec<(f64, Pair)>);

impl Fingers {
    pub fn moved(&mut self, by: Pair, now: f64) {
        self.0.retain(|(time, _)| now - time < LATELY);
        self.0.push((now, by));
    }

    /// Goes on from a place as fast as the fingers were when they left.
    pub fn lifted(&mut self, from: Pair, now: f64) -> Option<Glide> {
        let moves = std::mem::take(&mut self.0);
        let (first, last) = (moves.first()?.0, moves.last()?.0);
        // The first movement tells what happened before it.
        let sum = moves.iter().skip(1).fold((0.0, 0.0), |sum, (_, by)| (sum.0 + by.0, sum.1 + by.1));
        let time = last - first;
        if time <= 0.0 || sum.0.hypot(sum.1) / time < SLOW {
            return None;
        }
        let way = |sum: f64| sum / time * 1_000.0 / FLICK;
        Some(Self::glide(from, (way(sum.0), way(sum.1)), now))
    }

    fn glide(from: Pair, way: Pair, now: f64) -> Glide {
        Glide { from, way, friction: FLICK, start: now }
    }
}

/// Whether an event comes from the wheel of a mouse, which turns in clicks.
pub fn is_click(event: &WheelEvent) -> bool {
    let turned = |name: &str| {
        js_sys::Reflect::get(event, &JsValue::from_str(name)).ok().and_then(|value| value.as_f64()).unwrap_or_default()
    };
    let (across, down) = (turned("wheelDeltaX"), turned("wheelDeltaY"));
    event.delta_mode() != WheelEvent::DOM_DELTA_PIXEL
        || (across, down) != (0.0, 0.0) && across % 120.0 == 0.0 && down % 120.0 == 0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clicks_of_a_wheel_add_up() {
        let first = Glide::click((0.0, 100.0), (0.0, 50.0), None, 0.0);
        assert_eq!(first.place(0.0), (0.0, 100.0));
        assert!(first.place(40.0).1 > 120.0 && !first.is_over(40.0));
        let second = Glide::click(first.place(40.0), (0.0, 50.0), Some(first), 40.0);
        assert!((second.place(2_000.0).1 - 200.0).abs() < 0.01, "both arrive");
        assert!(second.is_over(2_000.0));
    }

    #[test]
    fn a_flick_goes_on_for_a_moment() {
        let mut fingers = Fingers::default();
        (0..10).for_each(|step| fingers.moved((0.0, 16.0), f64::from(step) * 16.0));
        let glide = fingers.lifted((0.0, 500.0), 150.0).unwrap();
        let speed = (glide.place(160.0).1 - 500.0) / 10.0;
        assert!((speed - 1.0).abs() < 0.05, "as fast as before, and not {speed}");
        assert!((glide.place(9_000.0).1 - 750.0).abs() < 0.01, "a quarter of a second further");
        assert!(fingers.lifted((0.0, 0.0), 200.0).is_none(), "only once");
    }

    #[test]
    fn fingers_that_have_come_to_rest_stay_there() {
        let mut fingers = Fingers::default();
        fingers.moved((0.0, 90.0), 0.0);
        assert!(fingers.clone().lifted((0.0, 0.0), 10.0).is_none(), "one movement has no speed");
        (0..10).for_each(|step| fingers.moved((0.0, 1.0), 120.0 + f64::from(step) * 10.0));
        assert!(fingers.lifted((0.0, 0.0), 230.0).is_none());
    }
}
