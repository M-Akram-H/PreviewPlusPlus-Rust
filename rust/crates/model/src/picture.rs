//! Changes to picture files (Swift: ImageEditor.swift, CropSelection in ImageCropView.swift).

use crate::{
    document::FileVersion,
    pdf::{Point, Rect},
};
use serde::{Deserialize, Serialize};

/// What the app knows about a picture file besides how it looks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PictureState {
    pub version: FileVersion,
    pub can_undo: bool,
    pub can_redo: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PictureEdit {
    pub base: FileVersion,
    /// Quarter turns, clockwise. They come before the crop.
    pub turns: u8,
    /// The part of the turned picture to keep.
    pub crop: Option<Crop>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum PictureSaved {
    InPlace(PictureState),
    /// The path of a PNG next to the picture, which is in a format that nothing here writes.
    AsCopy(String),
}

/// A part of a picture, in fractions of its size from the upper left corner.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Crop(pub Rect);

/// What a drag changes about a crop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CropPart {
    New,
    Inside,
    /// -1 is the left or upper edge, 1 the right or lower one, and 0 neither.
    Edge(i8, i8),
}

/// How close to an edge a drag has to begin to move it, in points.
const REACH: f64 = 12.0;

impl Crop {
    pub const WHOLE: Self = Self(Rect { x: 0.0, y: 0.0, width: 1.0, height: 1.0 });

    pub fn is_whole(self) -> bool {
        self == Self::WHOLE
    }

    /// Whole pixels of a picture of this size, at least one each way: left, top, width and height.
    pub fn pixels(self, (width, height): (u32, u32)) -> (u32, u32, u32, u32) {
        let along = |from: f64, to: f64, size: u32| {
            let size = f64::from(size.max(1));
            let low = (from * size).round().clamp(0.0, size - 1.0);
            let high = (to * size).round().clamp(low + 1.0, size);
            (low as u32, (high - low) as u32)
        };
        let (x, width) = along(self.0.x, self.0.right(), width);
        let (y, height) = along(self.0.y, self.0.bottom(), height);
        (x, y, width, height)
    }

    /// What is at a point of a picture that is shown in this size.
    pub fn part_at(self, at: Point, (width, height): (f64, f64)) -> CropPart {
        let edge = |at: f64, low: f64, high: f64| {
            let (to_low, to_high) = ((at - low).abs(), (at - high).abs());
            match to_low.min(to_high) {
                distance if distance > REACH => 0,
                _ if to_low < to_high => -1,
                _ => 1,
            }
        };
        let Rect { x: left, y: top, .. } = self.0;
        let frame =
            Rect { x: left * width, y: top * height, width: self.0.width * width, height: self.0.height * height };
        if !frame.expanded(REACH).contains(at) {
            return CropPart::New;
        }
        match (edge(at.x, frame.x, frame.right()), edge(at.y, frame.y, frame.bottom())) {
            (0, 0) if self.is_whole() => CropPart::New,
            (0, 0) => CropPart::Inside,
            (x, y) => CropPart::Edge(x, y),
        }
    }

    /// The crop after its `part` has been dragged from one point to another.
    pub fn dragged(self, part: CropPart, from: Point, to: Point, (width, height): (f64, f64)) -> Self {
        if width <= 0.0 || height <= 0.0 {
            return self;
        }
        let unit = |value: f64| value.clamp(0.0, 1.0);
        let (right, down) = ((to.x - from.x) / width, (to.y - from.y) / height);
        let Rect { x, y, width: wide, height: high } = self.0;
        match part {
            CropPart::New => {
                let corner = |at: Point| Point { x: unit(at.x / width), y: unit(at.y / height) };
                let new = Rect::spanning(corner(from), corner(to));
                // A click, or a line, chooses nothing.
                let is_area = new.width * width >= 4.0 && new.height * height >= 4.0;
                if is_area { Self(new) } else { self }
            }
            CropPart::Inside => {
                Self(Rect { x: (x + right).clamp(0.0, 1.0 - wide), y: (y + down).clamp(0.0, 1.0 - high), ..self.0 })
            }
            CropPart::Edge(across, along) => {
                let moved = |edge: i8, low: f64, high: f64, by: f64, least: f64| match edge {
                    -1 => (unit(low + by).min(high - least), high),
                    1 => (low, unit(high + by).max(low + least)),
                    _ => (low, high),
                };
                let (left, end) = moved(across, x, x + wide, right, wide.min(8.0 / width));
                let (top, bottom) = moved(along, y, y + high, down, high.min(8.0 / height));
                Self(Rect { x: left, y: top, width: end - left, height: bottom - top })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHOWN: (f64, f64) = (400.0, 200.0);

    fn at(x: f64, y: f64) -> Point {
        Point { x, y }
    }

    #[test]
    fn a_drag_chooses_moves_and_resizes() {
        assert_eq!(Crop::WHOLE.part_at(at(200.0, 100.0), SHOWN), CropPart::New);
        assert_eq!(Crop::WHOLE.dragged(CropPart::New, at(10.0, 10.0), at(11.0, 90.0), SHOWN), Crop::WHOLE);
        let crop = Crop::WHOLE.dragged(CropPart::New, at(300.0, 150.0), at(100.0, 50.0), SHOWN);
        assert_eq!(crop.0, Rect { x: 0.25, y: 0.25, width: 0.5, height: 0.5 });

        assert_eq!(crop.part_at(at(200.0, 100.0), SHOWN), CropPart::Inside);
        assert_eq!(crop.part_at(at(305.0, 45.0), SHOWN), CropPart::Edge(1, -1));
        assert_eq!(crop.part_at(at(200.0, 158.0), SHOWN), CropPart::Edge(0, 1));
        assert_eq!(crop.part_at(at(50.0, 100.0), SHOWN), CropPart::New);

        let moved = crop.dragged(CropPart::Inside, at(200.0, 100.0), at(4_000.0, 100.0), SHOWN);
        assert_eq!(moved.0, Rect { x: 0.5, ..crop.0 }, "it stays within the picture");
        let wider = crop.dragged(CropPart::Edge(1, 0), at(300.0, 100.0), at(340.0, 0.0), SHOWN);
        assert!((wider.0.width - 0.6).abs() < 1e-9 && wider.0.height == 0.5);
        let least = crop.dragged(CropPart::Edge(-1, 0), at(100.0, 100.0), at(390.0, 0.0), SHOWN);
        assert!((least.0.width * 400.0 - 8.0).abs() < 1e-9, "its edges do not pass each other");
    }

    #[test]
    fn whole_pixels_are_kept() {
        assert_eq!(Crop::WHOLE.pixels((30, 20)), (0, 0, 30, 20));
        let thin = Crop(Rect { x: 0.999, y: 0.5, width: 0.0001, height: 0.26 });
        assert_eq!(thin.pixels((30, 20)), (29, 10, 1, 5));
    }
}
