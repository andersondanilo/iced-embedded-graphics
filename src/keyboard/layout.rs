//! Placement of the keys, for rectangular and round screens.
//!
//! Everything is computed in whole pixels (ADR 0005); the only float math is
//! one square root per row of a round keyboard.
use super::Shape;
use super::pages::{Key, Page, ROWS};

use alloc::vec::Vec;
use iced_core::{Point, Rectangle};

/// Space between the keys and the edges of the keyboard.
const PADDING: i32 = 2;
/// Space between a key's cell and its face: faces are `2 * INSET` apart.
const INSET: i32 = 1;
/// The units of the widest row of every page (a letter is 2 units).
const UNITS: i32 = 20;

/// A key placed on the screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Placed {
    /// The key.
    pub key: Key,
    /// The area that reacts to touches. Cells of a row touch each other.
    pub cell: Rectangle,
    /// The area drawn, a little smaller than the cell.
    pub face: Rectangle,
}

/// The rows of a keyboard in some bounds: the top of the first row, the
/// height of a row and the area that hides the content.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Frame {
    shape: Shape,
    /// The bounds of the whole screen (the circle is inscribed in them).
    bounds: (i32, i32, i32, i32),
    top: i32,
    row_height: i32,
}

impl Frame {
    /// Computes the frame of a keyboard at the bottom of `bounds`.
    pub(crate) fn new(shape: Shape, bounds: Rectangle) -> Self {
        let (x, y) = (bounds.x as i32, bounds.y as i32);
        let (width, height) = (bounds.width as i32, bounds.height as i32);

        let (top, row_height) = match shape {
            Shape::Rectangle => {
                let row_height = (height / 8).clamp(22, 40);

                (y + height - PADDING - ROWS as i32 * row_height, row_height)
            }
            Shape::Round => {
                let diameter = width.min(height);
                let row_height = (diameter / 10).clamp(20, 40);
                // The bottom of the circle is too narrow for keys.
                let bottom = y + height / 2 + diameter / 2 - diameter * 3 / 20;

                (bottom - ROWS as i32 * row_height, row_height)
            }
        };

        Self {
            shape,
            bounds: (x, y, width, height),
            top,
            row_height,
        }
    }

    /// The area of the keyboard, from just above its first row to the
    /// bottom of the screen.
    pub(crate) fn area(&self) -> Rectangle {
        let (x, y, width, height) = self.bounds;
        let top = (self.top - PADDING).max(y);

        rect(x, top, width, y + height - top)
    }

    /// The height of the [`area`](Self::area).
    pub(crate) fn height(&self) -> f32 {
        self.area().height
    }

    /// The horizontal extent of a row: its left edge and width.
    fn row_extent(&self, row: i32, units: i32) -> (i32, i32) {
        let (x, y, width, height) = self.bounds;

        match self.shape {
            Shape::Rectangle => {
                let full = width - 2 * PADDING;
                let row_width = full * units / UNITS;

                (x + PADDING + (full - row_width) / 2, row_width)
            }
            Shape::Round => {
                // The widest the row can be with all its corners inside the
                // circle: the chord at the row edge farthest from the centre.
                let center = (x + width / 2, y + height / 2);
                let radius = width.min(height) / 2 - PADDING;
                let y0 = self.top + row * self.row_height;
                let dy = (y0 - center.1)
                    .abs()
                    .max((y0 + self.row_height - center.1).abs());
                let squared = radius * radius - dy * dy;
                let half = if squared > 0 {
                    libm::sqrtf(squared as f32) as i32
                } else {
                    0
                };

                (center.0 - half, 2 * half)
            }
        }
    }

    /// Places the keys of a page.
    pub(crate) fn keys(&self, page: Page) -> Vec<Placed> {
        let mut placed = Vec::new();

        for (row, keys) in page.rows().iter().enumerate() {
            let row = row as i32;
            let units: i32 = keys.iter().map(|key| i32::from(key.weight)).sum();
            let (left, width) = self.row_extent(row, units);
            let y = self.top + row * self.row_height;

            let mut start = 0;

            for key in *keys {
                let end = start + i32::from(key.weight);
                let x0 = left + width * start / units;
                let x1 = left + width * end / units;

                placed.push(Placed {
                    key: *key,
                    cell: rect(x0, y, x1 - x0, self.row_height),
                    face: rect(
                        x0 + INSET,
                        y + INSET,
                        x1 - x0 - 2 * INSET,
                        self.row_height - 2 * INSET,
                    ),
                });

                start = end;
            }
        }

        placed
    }
}

/// Returns the index of the key whose cell contains `point`, if any.
pub(crate) fn hit(keys: &[Placed], point: Point) -> Option<usize> {
    keys.iter().position(|placed| placed.cell.contains(point))
}

fn rect(x: i32, y: i32, width: i32, height: i32) -> Rectangle {
    Rectangle {
        x: x as f32,
        y: y as f32,
        width: width.max(0) as f32,
        height: height.max(0) as f32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced_core::Size;

    const PAGES: [Page; 3] = [Page::Letters, Page::Symbols, Page::Accents];

    fn screen(width: f32, height: f32) -> Rectangle {
        Rectangle::new(Point::ORIGIN, Size::new(width, height))
    }

    #[test]
    fn round_keys_fit_the_circle() {
        for diameter in [240.0, 360.0, 466.0] {
            let frame = Frame::new(Shape::Round, screen(diameter, diameter));
            let center = diameter / 2.0;

            for page in PAGES {
                for placed in frame.keys(page) {
                    let face = placed.face;

                    for (x, y) in [
                        (face.x, face.y),
                        (face.x + face.width, face.y),
                        (face.x, face.y + face.height),
                        (face.x + face.width, face.y + face.height),
                    ] {
                        let (dx, dy) = (x - center, y - center);

                        assert!(
                            dx * dx + dy * dy <= center * center,
                            "{page:?} {placed:?} at {diameter}",
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn keys_are_large_enough_to_touch() {
        for (shape, bounds) in [
            (Shape::Round, screen(240.0, 240.0)),
            (Shape::Rectangle, screen(240.0, 240.0)),
            (Shape::Rectangle, screen(320.0, 240.0)),
        ] {
            let frame = Frame::new(shape, bounds);

            for page in PAGES {
                for placed in frame.keys(page) {
                    assert!(
                        placed.face.width >= 16.0 && placed.face.height >= 18.0,
                        "{shape:?} {page:?} {placed:?}",
                    );
                }
            }
        }
    }

    #[test]
    fn keys_do_not_overlap_and_stay_in_the_area() {
        for shape in [Shape::Rectangle, Shape::Round] {
            let frame = Frame::new(shape, screen(240.0, 240.0));
            let area = frame.area();

            for page in PAGES {
                let keys = frame.keys(page);

                for (i, a) in keys.iter().enumerate() {
                    assert!(area.contains(a.face.position()), "{a:?}");
                    assert!(a.face.y + a.face.height <= area.y + area.height);

                    for b in &keys[i + 1..] {
                        assert!(
                            a.face.intersection(&b.face).is_none(),
                            "{a:?} {b:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn round_keyboard_starts_near_the_middle() {
        let frame = Frame::new(Shape::Round, screen(240.0, 240.0));

        assert_eq!(frame.area().y, 106.0);
        assert_eq!(frame.height(), 134.0);
    }

    #[test]
    fn rectangle_rows_are_centred() {
        let frame = Frame::new(Shape::Rectangle, screen(320.0, 240.0));
        let keys = frame.keys(Page::Letters);
        // `a`, the first key of the second (18 unit) row.
        let a = keys[10].cell;
        let l = keys[18].cell;

        assert_eq!(a.x - 2.0, 320.0 - 2.0 - (l.x + l.width));
        assert_eq!(frame.height(), 4.0 * 30.0 + 4.0);
    }

    #[test]
    fn hit_finds_the_cell() {
        let frame = Frame::new(Shape::Rectangle, screen(320.0, 240.0));
        let keys = frame.keys(Page::Letters);
        let q = keys[0].cell;

        assert_eq!(hit(&keys, q.center()), Some(0));
        assert_eq!(hit(&keys, Point::new(160.0, 10.0)), None);
    }
}
