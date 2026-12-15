//! The display list.
use crate::color::Paint;

use embedded_graphics::primitives::Rectangle;

/// A recorded primitive with its clip rectangle, in screen pixels.
///
/// `clip` is already intersected with the bounds of the primitive, so it is
/// also used to skip primitives outside of the strip being drawn.
#[derive(Debug, Clone)]
pub(crate) struct Item<C> {
    pub clip: Rectangle,
    pub primitive: Primitive<C>,
}

/// Something to draw, in integer screen coordinates.
#[derive(Debug, Clone)]
pub(crate) enum Primitive<C> {
    /// A (rounded) rectangle with an optional inner border.
    Quad(Quad<C>),
}

/// A (rounded) rectangle with an optional inner border.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Quad<C> {
    pub rect: Rectangle,
    /// Top left, top right, bottom right and bottom left radii.
    #[allow(dead_code)] // drawn in the next iteration
    pub radii: [u32; 4],
    pub fill: Option<Paint<C>>,
    pub border: Option<(u32, Paint<C>)>,
}
